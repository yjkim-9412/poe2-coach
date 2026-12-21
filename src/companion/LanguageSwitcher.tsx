import { tx, type Language } from "../shared/i18n";

function Flag({ country }: { country: Language }) {
  if (country === "en") return (
    <svg aria-hidden="true" viewBox="0 0 38 26" width="22" height="15">
      <rect width="38" height="26" fill="#fff" />
      <path d="M0 1h38M0 5h38M0 9h38M0 13h38M0 17h38M0 21h38M0 25h38" stroke="#b22234" strokeWidth="2" />
      <rect width="16" height="14" fill="#3c3b6e" />
      {Array.from({ length: 9 }, (_, row) =>
        Array.from({ length: row % 2 ? 5 : 6 }, (_, col) => (
          <path key={row * 6 + col} fill="#fff"
            transform={`translate(${1.5 + 2.6 * col + (row % 2) * 1.3} ${1.2 + 1.45 * row})`}
            d="M0 -.77 .17 -.24 .73 -.24 .28 .09 .45 .62 0 .29 -.45 .62 -.28 .09 -.73 -.24 -.17 -.24Z" />
        )),
      )}
    </svg>
  );
  return (
    <svg aria-hidden="true" viewBox="-36 -24 72 48" width="22" height="15">
      <rect x="-36" y="-24" width="72" height="48" fill="#fff" />
      <g transform="rotate(33.69)">
        <circle r="12" fill="#0047a0" />
        <path d="M-12 0a12 12 0 0 1 24 0a6 6 0 0 0-12 0a6 6 0 0 1-12 0" fill="#cd2e3a" />
      </g>
      {[[33.69, -1, 0], [33.69, 1, 7], [-33.69, -1, 2], [-33.69, 1, 5]].map(([angle, side, breaks]) => (
        <g key={angle * 10 + side} transform={`rotate(${angle}) translate(${side * 22} 0)`} stroke="#111" strokeWidth="2">
          {[0, 1, 2].map((i) => <path key={i} transform={`translate(${3 * (i - 1)} 0)`}
            d={breaks & (1 << i) ? "M0 -6v5.3M0 .7V6" : "M0 -6V6"} />)}
        </g>
      ))}
    </svg>
  );
}

export interface LanguageControl {
  language: Language;
  busy: boolean;
  onChange: (lang: Language) => void;
}

export function LanguageSwitcher({ language, busy, onChange }: LanguageControl) {
  return (
    <div className="languages" role="group" aria-label={tx("app.languageSwitcher.ariaLabel")}>
      {(["ko", "en"] as const).map((lang) => (
        <button key={lang} type="button" aria-pressed={language === lang} disabled={busy}
          title={tx(`app.languageSwitcher.${lang}Title`)} onClick={() => onChange(lang)}>
          <Flag country={lang} /><span lang={lang === "en" ? "en" : language}>{tx(`app.languageSwitcher.${lang}`)}</span>
        </button>
      ))}
    </div>
  );
}
