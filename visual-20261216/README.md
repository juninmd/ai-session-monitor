Static builds of the flyout for the PR screenshots (`vite build --base ./`, mock backend: outside
Tauri the UI runs on fabricated data). `antes/` is `master` at 41e7d50, `depois/` is
`claude/visual-desempenho`. Add `?mock=critical`, `?mock=errors`, `?mock=loading`, `?mock=fresh`
or `?mock=stale` for the other scenarios.
