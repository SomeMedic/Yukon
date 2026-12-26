type Measured = { deltaText: string; yukonText: string; rivalText: string };

export const highlight = (row: Measured | undefined, name: string) =>
  row ? [{ figure: row.deltaText, label: `${name} (${row.yukonText} vs ${row.rivalText})` }] : [];

export const result = (row: Measured | undefined, name: string) =>
  row ? [`${row.deltaText} ${name} (${row.yukonText} vs ${row.rivalText})`] : [];

export const including = (results: string[], locale: "en-US" | "en-GB") =>
  results.length ? ` — including ${new Intl.ListFormat(locale).format(results)}` : "";
