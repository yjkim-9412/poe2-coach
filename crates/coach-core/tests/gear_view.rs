mod common;

use coach_core::gamedata::GameData;
use coach_core::gear::{read_gear, Element, GearSlot, GearStore, ResistSource, SyncSource};
use coach_core::gear_view::{gear_view, place, review_request, Mark, Verdict};
use coach_core::plan::{validate, ResolvedPlan};
use serde_json::json;

fn xml() -> String {
    std::fs::read_to_string(format!("{}/tests/fixtures/pob/gear-monk.xml", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// The example plan with armour rules in its second stage (level 31–60) and Matsya as a key item.
fn plan() -> ResolvedPlan {
    let edited = common::example_with(|v| {
        let wanted = json!(["최대 생명력", "원소 저항"]);
        let slots = v["stages"][1]["slots"].as_array_mut().unwrap();
        for slot in ["helmet", "body", "gloves", "ring1", "ring2", "belt"] {
            slots.push(json!({ "slot": slot, "wanted_mods_ko": wanted }));
        }
        v["key_items"].as_array_mut().unwrap().push(json!({
            "slot": "weapon", "kind": "unique", "ref": "Matsya", "why_ko": "빌드 파일에 적힌 주력 무기예요."
        }));
    });
    let (r, rep) = validate(&edited, GameData::bundled());
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    r.unwrap()
}

fn synced(text: &str) -> GearStore {
    let mut store = GearStore::default();
    store.apply(read_gear(text).unwrap(), SyncSource::Code, 1_000, None);
    store
}

/// The fixture synced over an earlier sync whose gloves had cold resistance.
fn synced_after_glove_swap() -> GearStore {
    let old = xml().replace("+20 to Accuracy Rating\n+7 to Dexterity", "+18% to Cold Resistance");
    let mut store = synced(&old);
    store.apply(read_gear(&xml()).unwrap(), SyncSource::Code, 2_000, None);
    store
}

#[test]
fn each_slot_gets_a_verdict_from_the_build() {
    let view = gear_view(&synced(&xml()), Some(&plan())).unwrap();
    let verdict = |s: GearSlot| view.slots.iter().find(|v| v.slot == s).unwrap().verdict;
    assert_eq!(verdict(GearSlot::Weapon), Verdict::Key);
    assert_eq!(verdict(GearSlot::Offhand), Verdict::TwoHanded);
    assert_eq!(verdict(GearSlot::Body), Verdict::Fit);
    assert_eq!(verdict(GearSlot::RingLeft), Verdict::Fit);
    assert_eq!(verdict(GearSlot::Belt), Verdict::Fit);
    assert_eq!(verdict(GearSlot::Helmet), Verdict::Maybe);
    assert_eq!(verdict(GearSlot::RingRight), Verdict::Poor);
    assert_eq!(verdict(GearSlot::Gloves), Verdict::Poor);
    assert_eq!(verdict(GearSlot::Boots), Verdict::NoCriteria);
    assert_eq!(view.slots.len(), 10);
    assert_eq!(Verdict::Maybe.label_ko(), "△ 쓸 만해요");
    assert_eq!(Verdict::Key.label_ko(), "★ 핵심 아이템");
}

#[test]
fn the_reason_names_what_is_there_and_what_is_missing() {
    let view = gear_view(&synced(&xml()), Some(&plan())).unwrap();
    let reason = |s: GearSlot| view.slots.iter().find(|v| v.slot == s).unwrap().reason_ko.clone();
    assert_eq!(reason(GearSlot::Helmet), "최대 생명력은 있지만 원소 저항이 없어요.");
    assert_eq!(reason(GearSlot::RingRight), "빌드 1순위인 최대 생명력이 없어요. 번개 저항은 이미 다 찼어요.");
    assert_eq!(reason(GearSlot::Body), "최대 생명력, 원소 저항이 붙어 있어요.");
    assert_eq!(reason(GearSlot::Weapon), "빌드 파일에 적힌 주력 무기예요.");
    assert!(reason(GearSlot::Offhand).contains("양손 무기라 보조 손에는 아무것도 끼지 않아요"));
    assert!(reason(GearSlot::Boots).contains("신발 기준이 없어요"));
}

#[test]
fn a_slot_shows_its_name_mods_and_free_room() {
    let view = gear_view(&synced(&xml()), Some(&plan())).unwrap();
    let ring = view.slots.iter().find(|v| v.slot == GearSlot::RingLeft).unwrap();
    assert_eq!(ring.part_ko, "반지 왼쪽");
    assert_eq!(ring.name_ko, "희귀 사파이어 반지");
    assert_eq!(ring.meta_ko, "아이템 레벨 43");
    let sides: Vec<&str> = ring.mods.iter().map(|m| m.side_ko.as_str()).collect();
    assert_eq!(sides, ["기본", "접두", "접미", "접미"]);
    assert_eq!(ring.mods[1].text, "생명력 최대치 +58");
    let room = ring.room.unwrap();
    assert_eq!((room.prefix_used, room.prefix_max, room.suffix_used, room.suffix_max), (1, 3, 2, 3));

    let weapon = view.slots.iter().find(|v| v.slot == GearSlot::Weapon).unwrap();
    assert_eq!(weapon.name_ko, "마챠");
    assert!(weapon.mods.iter().all(|m| m.side_ko == "고유"));
    assert!(weapon.room.is_none());
    let off = view.slots.iter().find(|v| v.slot == GearSlot::Offhand).unwrap();
    assert!(off.item.is_none());
    assert_eq!(off.name_ko, "비어 있음");
}

#[test]
fn without_a_build_nothing_is_judged() {
    let view = gear_view(&synced(&xml()), None).unwrap();
    let helm = view.slots.iter().find(|v| v.slot == GearSlot::Helmet).unwrap();
    assert_eq!(helm.verdict, Verdict::NoCriteria);
    assert_eq!(helm.reason_ko, "빌드를 고르면 이 장비를 판단해요.");
    assert!(gear_view(&GearStore::default(), None).is_none());
}

#[test]
fn the_resistance_table_reads_like_the_screen() {
    let view = gear_view(&synced(&xml()), Some(&plan())).unwrap();
    assert_eq!(view.resists.source, ResistSource::Pob);
    assert_eq!(view.resists.source_ko, "PoB 계산값 · 패시브·젬 포함");
    let row = |e: Element| view.resists.rows.iter().find(|r| r.element == e).unwrap().clone();
    let fire = row(Element::Fire);
    assert_eq!((fire.shown, fire.gap_ko.as_str(), fire.mark), (68, "7% 모자라요", Mark::Almost));
    let cold = row(Element::Cold);
    assert_eq!((cold.shown, cold.gap_ko.as_str(), cold.mark), (41, "34% 모자라요", Mark::Urgent));
    let light = row(Element::Lightning);
    assert_eq!((light.shown, light.gap_ko.as_str(), light.mark), (75, "다 찼어요 · 12% 넘침", Mark::Enough));
    let chaos = row(Element::Chaos);
    assert_eq!((chaos.shown, chaos.gap_ko.as_str(), chaos.mark), (0, "—", Mark::Later));
    assert_eq!(Mark::Urgent.label_ko(), "✕ 가장 급해요");
    assert_eq!(Mark::Short.label_ko(), "✕ 모자라요");
}

#[test]
fn gear_only_resistances_say_so() {
    let no_stats = xml().lines().filter(|l| !l.contains("PlayerStat")).collect::<Vec<_>>().join("\n");
    let view = gear_view(&synced(&no_stats), Some(&plan())).unwrap();
    assert_eq!(view.resists.source, ResistSource::GearOnly);
    assert_eq!(view.resists.source_ko, "장비만 · 패시브 빠짐");
}

#[test]
fn a_changed_slot_keeps_what_was_there_and_what_was_lost() {
    let view = gear_view(&synced_after_glove_swap(), Some(&plan())).unwrap();
    let gloves = view.slots.iter().find(|v| v.slot == GearSlot::Gloves).unwrap();
    assert!(gloves.changed);
    let prev = gloves.previous_ko.as_deref().unwrap();
    assert!(prev.contains("(냉기 저항 +18%)"), "{prev}");
    assert!(prev.ends_with("가장 모자란 냉기 저항이 더 떨어졌어요."), "{prev}");
    assert!(view.slots.iter().filter(|v| v.slot != GearSlot::Gloves).all(|v| !v.changed && v.previous_ko.is_none()));
    assert!(gloves.better_before);
    assert_eq!(gloves.short_ko, "✕ 이전 것이 나아요");
    let ring = view.slots.iter().find(|v| v.slot == GearSlot::RingRight).unwrap();
    assert_eq!(ring.short_ko, "✕ 최대 생명력이 없어요");
    assert!(!ring.better_before);
}

#[test]
fn the_first_sync_marks_nothing_as_changed() {
    let view = gear_view(&synced(&xml()), Some(&plan())).unwrap();
    assert!(view.slots.iter().all(|v| !v.changed));
}

#[test]
fn what_to_change_first_puts_a_worse_swap_on_top() {
    let view = gear_view(&synced_after_glove_swap(), Some(&plan())).unwrap();
    let parts: Vec<GearSlot> = view.priorities.iter().map(|p| p.slot).collect();
    assert_eq!(parts, [GearSlot::Gloves, GearSlot::RingRight, GearSlot::Helmet]);
    assert!(view.priorities[0].text_ko.ends_with("동기화 전 장갑이 더 나았어요."), "{}", view.priorities[0].text_ko);
    assert_eq!(view.priorities[2].text_ko, "접미 2자리가 비어 있어 냉기 저항을 노려 볼 만해요.");
}

/// The character cards' "빌드에 맞는 장비" (spec 6.7): the slots the tab judges "△ 쓸 만해요" or better, of the slots
/// that can hold an item.
#[test]
fn fit_count_counts_the_slots_judged_usable_or_better() {
    let view = gear_view(&synced(&xml()), Some(&plan())).unwrap();
    let usable = [Verdict::Key, Verdict::Fit, Verdict::Maybe];
    let fit = view.slots.iter().filter(|s| usable.contains(&s.verdict)).count();
    assert_eq!(fit, 5, "the weapon (key), body, left ring and belt (fit) and the helmet (maybe)");
    assert_eq!(view.fit_count(), [5, 9], "the offhand of the two-handed weapon is no slot to fill");
    assert_eq!(gear_view(&synced(&xml()), None).unwrap().fit_count(), [0, 9], "nothing is judged without a build");
}

#[test]
fn worn_key_items_are_counted() {
    let view = gear_view(&synced(&xml()), Some(&plan())).unwrap();
    assert_eq!(view.key_items_ko.as_deref(), Some("★ 빌드 핵심 아이템 2개 중 1개 착용 · 마챠"));
    assert!(gear_view(&synced(&xml()), None).unwrap().key_items_ko.is_none());
}

#[test]
fn the_review_request_sends_gear_but_no_names_or_code() {
    let secret = xml().replace(
        "<Build ",
        "<Import lastAccountHash=\"SecretAccount#1234\" lastCharacterHash=\"SecretMonkName\"/>\n<Build ",
    );
    let store = synced(&secret);
    let plan = plan();
    let ask = review_request(&store, &plan, GearSlot::RingRight).unwrap();
    let all = format!("{}{}{}", ask.request.system, ask.request.build_context, ask.request.user);
    for banned in ["SecretAccount", "SecretMonkName", "PathOfBuilding", "Rarity:", "<Item"] {
        assert!(!all.contains(banned), "{banned} was sent");
    }
    assert!(ask.request.user.contains("지금 저항: 화염 68%, 냉기 41%, 번개 87%(최대 75%), 카오스 0%"), "{}", ask.request.user);
    assert!(ask.request.user.contains("마나 최대치 +41"));
    assert_eq!(ask.item_key, store.current.as_ref().unwrap().items[&GearSlot::RingRight].key());
    // The saved review is found by the question without the resistances, which other slots move.
    assert!(!ask.plain_user.contains("지금 저항"));
    assert!(ask.request.user.ends_with(&ask.plain_user));
    assert!(review_request(&store, &plan, GearSlot::Offhand).is_none());
}

#[test]
fn the_review_request_names_the_old_item_of_a_swapped_slot() {
    let store = synced_after_glove_swap();
    let ask = review_request(&store, &plan(), GearSlot::Gloves).unwrap();
    assert!(ask.request.user.contains("동기화 전에 끼던 장갑 옵션: 냉기 저항 +18%"), "{}", ask.request.user);
}

#[test]
fn a_saved_item_goes_where_it_helps_most() {
    let mut store = synced(&xml());
    let snap = store.current.as_ref().unwrap();
    let worn_left = snap.items[&GearSlot::RingLeft].clone();
    let mut other_ring = worn_left.clone();
    other_ring.explicits[0].text = "+40 to maximum Life".into();
    // The same ring stays where it is; another one replaces the ring that fits the build worse.
    assert_eq!(place(&store, Some(&plan()), &worn_left), Some(GearSlot::RingLeft));
    assert_eq!(place(&store, Some(&plan()), &other_ring), Some(GearSlot::RingRight));
    // An empty ring slot comes first.
    store.current.as_mut().unwrap().items.remove(&GearSlot::RingLeft);
    assert_eq!(place(&store, Some(&plan()), &other_ring), Some(GearSlot::RingLeft));
    // Gloves have one place; something that is no gear has none.
    let gloves = snap_item(&store, GearSlot::Gloves);
    assert_eq!(place(&store, None, &gloves), Some(GearSlot::Gloves));
    let mut flask = gloves;
    flask.item_class = Some("Life Flasks".into());
    assert_eq!(place(&store, None, &flask), None);
}

fn snap_item(store: &GearStore, slot: GearSlot) -> coach_core::gear::GearItem {
    store.current.as_ref().unwrap().items[&slot].clone()
}
