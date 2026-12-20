//! Only completed exchanges go on disk. Streaming fragments, account errors and
//! the game context used to construct prompts are never part of the archive.
use crate::ai::{ChatAnswer, Provider, Source};
use coach_core::prompts::ChatTurn;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const VERSION: u8 = 1;
const CHAT_MEMORY_TURNS: usize = 200;
const SAVE_ERROR: &str = "대화를 저장하지 못했어요. 저장 공간과 폴더 권한을 확인해 주세요.";

#[derive(Clone, Serialize, Deserialize)]
struct Exchange {
    question: String,
    text: String,
    sources: Vec<Source>,
    model: String,
    provider: Provider,
}

#[derive(Serialize, Deserialize)]
struct Session {
    id: u32,
    updated_at: i64,
    exchanges: Vec<Exchange>,
}

#[derive(Serialize, Deserialize)]
struct Archive {
    version: u8,
    active: Option<u32>,
    last_id: u32,
    // Most recently answered first. Starting a blank chat doesn't create an entry.
    sessions: Vec<Session>,
}

impl Archive {
    fn read(path: &Path) -> io::Result<Self> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::empty()),
            Err(e) => return Err(e),
        };
        let data: Self = serde_json::from_slice(&bytes)?;
        let mut ids = HashSet::new();
        if data.version != VERSION
            || data.sessions.iter().any(|s| {
                s.id == 0
                    || !ids.insert(s.id)
                    || s.exchanges.is_empty()
                    || chrono::DateTime::from_timestamp_millis(s.updated_at).is_none()
            })
            || data.active.is_some_and(|id| !ids.contains(&id))
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(data)
    }

    fn empty() -> Self {
        Self { version: VERSION, active: None, last_id: 0, sessions: Vec::new() }
    }

    fn current(&self) -> Option<usize> {
        let id = self.active?;
        self.sessions.iter().position(|s| s.id == id)
    }

    fn exchanges(&self) -> &[Exchange] {
        self.current().map_or(&[], |i| self.sessions[i].exchanges.as_slice())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: u32,
    title: String,
    updated_at: i64,
    count: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChatIndex {
    active: Option<u32>,
    sessions: Vec<Summary>,
    warning: Option<&'static str>,
}

#[derive(Serialize)]
pub struct ChatView {
    index: ChatIndex,
    exchanges: Vec<Exchange>,
}

pub(super) struct History {
    path: PathBuf,
    archive: Archive,
    read_only: bool,
    unsaved: bool,
}

impl History {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("history").join("chats.json");
        let result = Archive::read(&path);
        let read_only = result.is_err();
        Self { path, archive: result.unwrap_or_else(|_| Archive::empty()), read_only, unsaved: false }
    }

    fn save(&self) -> io::Result<()> {
        if self.read_only {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let dir = self.path.parent().unwrap();
        std::fs::create_dir_all(dir)?;
        // A failed write or replacement leaves the last good archive untouched.
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        let mut writer = io::BufWriter::new(tmp.as_file_mut());
        serde_json::to_writer(&mut writer, &self.archive)?;
        writer.flush()?;
        drop(writer);
        tmp.as_file().sync_all()?;
        tmp.persist(&self.path)?;
        Ok(())
    }

    fn index(&self) -> ChatIndex {
        let sessions = self
            .archive
            .sessions
            .iter()
            .map(|s| {
                let first = &s.exchanges[0].question;
                let title: String = first.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect();
                Summary { id: s.id, title, updated_at: s.updated_at, count: s.exchanges.len() }
            })
            .collect();
        let warning = if self.read_only {
            Some(tr!("저장된 대화 파일을 읽을 수 없어 원본을 보존했어요. 이번 대화는 앱을 종료하면 사라져요.", "Could not read the saved chat file, so the original file was preserved. This chat will not persist after closing the app."))
        } else if self.unsaved {
            Some(tr!("대화가 이 PC에 저장되지 않았어요. 다음 답변을 받거나 대화를 전환할 때 다시 저장해요.", "This chat was not saved to your PC. Saving will retry on the next reply or when switching chats."))
        } else {
            None
        };
        ChatIndex { active: self.archive.active, sessions, warning }
    }

    pub fn view(&self) -> ChatView {
        ChatView { index: self.index(), exchanges: self.archive.exchanges().to_vec() }
    }

    /// Keep the entire transcript for the reader, but bound the context as before.
    pub fn prompt_turns(&self) -> Vec<ChatTurn> {
        let pairs = self.archive.exchanges();
        pairs[pairs.len().saturating_sub(CHAT_MEMORY_TURNS / 2)..]
            .iter()
            .flat_map(|e| {
                let sources = e.sources.iter().map(|s| s.url.clone()).collect();
                [ChatTurn::question(&e.question), ChatTurn::answer(&e.text, &e.model, sources)]
            })
            .collect()
    }

    pub fn remember(&mut self, question: String, answer: &ChatAnswer) -> ChatIndex {
        let data = &mut self.archive;
        let mut session = match data.current() {
            Some(i) => data.sessions.remove(i),
            None => {
                loop {
                    data.last_id = data.last_id.wrapping_add(1).max(1);
                    if !data.sessions.iter().any(|s| s.id == data.last_id) {
                        break;
                    }
                }
                Session { id: data.last_id, updated_at: 0, exchanges: vec![] }
            }
        };
        session.updated_at = chrono::Utc::now().timestamp_millis();
        session.exchanges.push(Exchange {
            question,
            text: answer.text.clone(),
            sources: answer.sources.clone(),
            model: answer.model.to_owned(),
            provider: answer.provider,
        });
        data.active = Some(session.id);
        data.sessions.insert(0, session);
        // A storage failure must not discard an answer or trigger a second AI call.
        self.unsaved = self.save().is_err();
        self.index()
    }

    pub fn select(&mut self, id: Option<u32>) -> Result<ChatView, String> {
        if id.is_some_and(|id| !self.archive.sessions.iter().any(|s| s.id == id)) {
            return Err(tr!("선택한 대화를 찾을 수 없어요.", "Could not find the selected chat.").into());
        }
        let previous = self.archive.active;
        self.archive.active = id;
        if !self.read_only && self.save().is_err() {
            self.archive.active = previous;
            return Err(tr!(SAVE_ERROR, "Could not save chat history. Check available disk space and folder permissions.").into());
        }
        self.unsaved = false;
        Ok(self.view())
    }

    pub fn delete(&mut self, id: u32) -> Result<ChatView, String> {
        let i = self.archive.current().filter(|_| self.archive.active == Some(id)).ok_or(tr!("삭제할 대화를 다시 선택해 주세요.", "Please re-select the chat to delete."))?;
        let removed = self.archive.sessions.remove(i);
        self.archive.active = None;
        if !self.read_only && self.save().is_err() {
            self.archive.sessions.insert(i, removed);
            self.archive.active = Some(id);
            return Err(tr!(SAVE_ERROR, "Could not save chat history. Check available disk space and folder permissions.").into());
        }
        self.unsaved = false;
        Ok(self.view())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai;
    use crate::chat::ChatReply;

    fn answer(text: &str) -> ChatAnswer {
        ChatAnswer {
            text: text.into(),
            sources: vec![ai::Source { title: "poe2db.tw/a".into(), url: "https://poe2db.tw/a".into() }],
            model: "Codex gpt-6.3-astra",
            provider: ai::Provider::Codex,
            skips: vec![],
        }
    }

    #[test]
    fn history_keeps_who_answered_and_sources() {
        let dir = tempfile::tempdir().unwrap();
        History::load(dir.path()).remember("질문".into(), &answer("답"));
        let h = History::load(dir.path()).prompt_turns();
        assert_eq!(h.len(), 2);
        assert_eq!((h[0].text.as_str(), h[1].text.as_str()), ("질문", "답"));
        assert_eq!(h[1].by.as_deref(), Some("Codex gpt-6.3-astra"));
        assert_eq!(h[1].sources, ["https://poe2db.tw/a"]);
    }

    #[test]
    fn memory_keeps_the_last_200_turns() {
        let dir = tempfile::tempdir().unwrap();
        let mut history = History::load(dir.path());
        for n in 0..150 {
            history.remember(format!("질문 {n}"), &answer("답"));
        }
        let history = History::load(dir.path());
        let h = history.prompt_turns();
        assert_eq!(history.view().exchanges.len(), 150);
        assert_eq!(h.len(), 200);
        assert_eq!(h[0].role, coach_core::prompts::Role::User);
        assert_eq!(h[0].text, "질문 50");
    }

    #[test]
    fn selected_session_and_only_its_context_survive_restart() {
        let dir = tempfile::tempdir().unwrap();
        let mut h = History::load(dir.path());
        assert!(h.view().index.sessions.is_empty());
        assert!(!h.path.exists());
        let a = h.remember("첫 질문\n  장비".into(), &answer("활을 유지하세요.")).active.unwrap();
        h.select(None).unwrap();
        assert!(History::load(dir.path()).prompt_turns().is_empty());
        let b = h.remember("패시브 질문".into(), &answer("민첩")).active.unwrap();
        assert_ne!(a, b);
        let first = h.select(Some(a)).unwrap();
        assert_eq!(first.exchanges.len(), 1);
        assert_eq!(first.index.sessions[1].title, "첫 질문 장비");
        assert_eq!(first.exchanges[0].sources[0].title, "poe2db.tw/a");
        assert_eq!(first.exchanges[0].provider, Provider::Codex);
        let mut h = History::load(dir.path());
        assert_eq!(h.index(), first.index);
        let context = h.prompt_turns();
        assert_eq!(context.len(), 2);
        assert_eq!(context[1].text, "활을 유지하세요.");
        let index = h.remember("보조 젬은?".into(), &answer("추가 투사체")).sessions;
        assert_eq!((index[0].id, index[0].count), (a, 2));
        assert_eq!(h.select(Some(b)).unwrap().exchanges[0].text, "민첩");
    }

    #[test]
    fn cannot_delete_an_inactive_session_and_deleted_chat_does_not_return() {
        let dir = tempfile::tempdir().unwrap();
        let mut h = History::load(dir.path());
        let a = h.remember("보존".into(), &answer("원래 답")).active.unwrap();
        h.select(None).unwrap();
        let b = h.remember("삭제 대상".into(), &answer("삭제할 답")).active.unwrap();
        assert!(h.delete(a).is_err());
        assert!(h.select(Some(999)).is_err());
        assert_eq!(h.index().active, Some(b));
        h.delete(b).unwrap();
        let mut h = History::load(dir.path());
        assert_eq!(h.index().active, None);
        assert_eq!(h.index().sessions.len(), 1);
        assert!(h.select(Some(b)).is_err());
        assert_eq!(h.select(Some(a)).unwrap().exchanges[0].text, "원래 답");
        assert!(!std::fs::read_to_string(h.path).unwrap().contains("삭제할 답"));
    }

    #[test]
    fn archive_excludes_transient_errors_while_reply_includes_them() {
        let dir = tempfile::tempdir().unwrap();
        let mut h = History::load(dir.path());
        let mut answer = answer("정상 응답");
        let reason = crate::accounts::Reason::Failed { message: "private-error".into() };
        answer.skips.push(ai::Skip { provider: Provider::Claude, reason });
        let index = h.remember("질문".into(), &answer);
        let reply = serde_json::to_value(ChatReply::Answer { answer, index }).unwrap();
        assert_eq!(reply["kind"], "answer");
        assert_eq!(reply["text"], "정상 응답");
        assert_eq!(reply["index"]["active"], 1);
        assert!(reply["index"]["sessions"][0]["updatedAt"].is_number());
        assert!(reply.to_string().contains("private-error"));
        assert!(!std::fs::read_to_string(h.path).unwrap().contains("private-error"));
    }

    #[test]
    fn invalid_date_cannot_break_the_session_picker() {
        let dir = tempfile::tempdir().unwrap();
        let mut h = History::load(dir.path());
        h.remember("질문".into(), &answer("답"));
        h.archive.sessions[0].updated_at = i64::MAX;
        h.save().unwrap();
        let index = History::load(dir.path()).index();
        assert!(index.warning.is_some());
        assert!(index.sessions.is_empty());
    }

    #[test]
    fn corrupt_or_newer_archive_is_preserved_even_after_reply() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("history/chats.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        for raw in [
            "{",
            r#"{"version":2,"last_id":0,"active":null,"sessions":[]}"#,
            r#"{"version":1,"last_id":1,"active":1,"sessions":[]}"#,
        ] {
            std::fs::write(&path, raw).unwrap();
            let mut h = History::load(dir.path());
            assert!(h.index().warning.is_some());
            let idx = h.remember("임시".into(), &answer("메모리"));
            assert!(idx.warning.is_some());
            assert_eq!(h.prompt_turns()[1].text, "메모리");
            h.select(None).unwrap();
            h.select(idx.active).unwrap();
            h.delete(idx.active.unwrap()).unwrap();
            assert_eq!(std::fs::read_to_string(&path).unwrap(), raw);
        }
    }

    #[test]
    fn failed_replacement_keeps_reply_and_rolls_back_selection_and_deletion() {
        let dir = tempfile::tempdir().unwrap();
        let mut h = History::load(dir.path());
        let id = h.remember("처음".into(), &answer("저장됨")).active.unwrap();
        let original = h.path.clone();
        // A directory cannot be replaced by a tempfile, even as an administrator.
        h.path = dir.path().join("history/blocked");
        std::fs::create_dir(&h.path).unwrap();
        assert!(h.remember("후속".into(), &answer("저장 대기")).warning.is_some());
        assert!(h.select(None).is_err());
        assert!(h.delete(id).is_err());
        assert_eq!(h.index().active, Some(id));
        assert_eq!(h.prompt_turns().len(), 4);
        assert_eq!(History::load(dir.path()).prompt_turns().len(), 2);
        assert_eq!(std::fs::read_dir(h.path.parent().unwrap()).unwrap().count(), 2);
        h.path = original;
        assert!(h.select(None).unwrap().index.warning.is_none());
        let mut h = History::load(dir.path());
        assert_eq!(h.select(Some(id)).unwrap().exchanges[1].text, "저장 대기");
    }
}
