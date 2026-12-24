# Review & Development Roadmap (2026-12)

Revisão técnica completa do repositório (frontend React/TypeScript, core Rust/Tauri e os 16 coletores) consolidando **todos os bugs identificados**, **dívida técnica / drift de documentação** e **novas features priorizadas**, com prints da interface atual em execução no modo mock.

> **Base revisada:** `9a55dda` (`master`)
> **Saúde da base:** zero `unsafe`, zero `unwrap` fora de testes, zero `TODO`/`FIXME`, todos os 16 coletores usam `SafeClient` e fazem gate antes de I/O, e `src/lib/usage.ts` está em paridade total com `crates/usage-model/src/status.rs`.

---

## Evidências visuais (prints da UI atual)

| Triage (demo) | Detalhe do provedor (`z.ai`) |
| --- | --- |
| ![Triage demo](evidence/2026-12-review/01-triage-demo.png) | ![Detail drawer](evidence/2026-12-review/02-detail-drawer.png) |

| Paleta de comandos (`Ctrl+K`) | Cenário crítico (`?mock=critical`) |
| --- | --- |
| ![Command palette](evidence/2026-12-review/03-command-palette.png) | ![Critical state](evidence/2026-12-review/04-horizon-critical.png) |

| Configurações de atualização (`Updates`) | Cenário de erros (`?mock=errors`) |
| --- | --- |
| ![Settings update](evidence/2026-12-review/05-settings-update.png) | ![Errors state](evidence/2026-12-review/06-errors-state.png) |

---

## 1. Bugs — Alta prioridade (Frontend)

- [ ] **Foco roubado/conflitante ao descartar rascunhos**
  - Arquivos: `src/app/context/draftContext.tsx:88-98`, `src/components/shell/PendingChanges.tsx:26-31`
  - Problema: `discard()` executa `prompt.action()` e depois `prompt.origin?.focus()`; em paralelo, o cleanup do `useEffect` de `PendingChanges` também foca `origin` no unmount, puxando o foco de volta mesmo após navegação/fechamento.
  - Ação: restaurar foco em `origin` somente no cancelamento (`onCancel`), não após `onDiscard`.

- [ ] **Botão "Review" não funciona em `UpdateSettings`**
  - Arquivo: `src/components/settings/UpdateSettings.tsx:85-98`
  - Problema: chama `document.getElementById(entry.id)?.focus()`, mas o campo sujo está em outra seção desmontada enquanto `UpdateSettings` está aberta (`getElementById` retorna `null`).
  - Ação: navegar até a seção dona do campo pendente antes de focar o elemento.

- [ ] **Race conditions no `useSettingsState.load()`**
  - Arquivo: `src/app/hooks/useSettingsState.ts:72-87`
  - Problema: não há cancelamento nem contador de revisão; respostas antigas de `getSettings()`/`secretStatus()` podem sobrescrever um `save()`, `reload()`, `setSecret()` ou `clearSecret()` mais recente.
  - Ação: adicionar token/revisão incremental e ignorar respostas obsoletas.

- [ ] **Clobbering em chamadas concorrentes no `useAsyncAction`**
  - Arquivos: `src/app/hooks/useAsyncAction.ts:24-36`, `src/app/hooks/useUpdateState.ts:14-35`
  - Problema: `pending` é booleano em vez de contador in-flight e não há sequence guard; além disso, falhas do `load` inicial caem em `action.error` e aparecem como erro de ação do usuário.
  - Ação: usar contador in-flight + sequence ID e separar erro de carregamento inicial de erro de ação manual.

- [ ] **Janela expirada anuncia `"0 minutes left"` para leitores de tela**
  - Arquivo: `src/home/QuotaSheet.tsx:131-135`
  - Problema: checa `model.leftMin === null`, mas `minutesLeft()` (`src/lib/usage.ts:41-43`) faz floor em `0` para janelas expiradas.
  - Ação: checar `model.expired` antes de anunciar o tempo restante.

- [ ] **Foco da paleta (`Ctrl+K`) e do drawer**
  - Arquivo: `src/home/useOverlays.ts:40-50`
  - Problema: pressionar `Ctrl+K` com a paleta já aberta sobrescreve `opener.current` com o próprio `<input>` da paleta; `showDetail()` também não limpa o `opener.current` anterior.
  - Ação: alternar/ignorar `Ctrl+K` quando já aberta e limpar/atualizar `opener.current` em `showDetail()`.

- [ ] **Histórico mantém dados do harness anterior durante fetch**
  - Arquivo: `src/app/hooks/useHistory.ts:17-27`
  - Problema: ao trocar de harness (ou reativar o hook), `state` não volta para `{ status: 'loading' }` antes da nova requisição.
  - Ação: resetar para `loading` na troca de `harness` (mantendo o guard existente em `HistoryBoard`).

---

## 2. Bugs — Média prioridade (Rust, Tauri e Coletores)

### Rust / Tauri
- [ ] **Validar `EventHook::program` com `is_plain_local()`**
  - Arquivos: `crates/app-core/src/validate.rs:45-54`, `crates/usage-model/src/settings/hooks.rs:50-58`
  - Problema: `Path::is_absolute()` no Windows aceita caminhos UNC (`\\host\share\hook.exe`) e dispositivos reservados; hooks inválidos também são descartados silenciosamente em `normalize_hooks()`.
  - Ação: validar com `is_plain_local()` e retornar `InvalidInput` em `save_settings`.

- [ ] **`fsutil::atomic_write` falha para nomes relativos sem diretório**
  - Arquivo: `crates/usage-support/src/fsutil.rs:37-38`
  - Problema: `Path::new("settings.json").parent()` retorna `Some("")` e `create_dir_all("")` retorna `NotFound`.
  - Ação: usar `.filter(|dir| !dir.as_os_str().is_empty()).unwrap_or(Path::new("."))` (como já faz `crates/statusline-shim/src/atomic.rs:16`).

- [ ] **Limite de concorrência e kill de árvore nos event hooks**
  - Arquivo: `src-tauri/src/hooks.rs:30-46`
  - Problema: cria uma `std::thread::spawn` por execução sem limite e `child.kill()` não encerra subprocessos filhos no timeout; também não define `current_dir` neutro.
  - Ação: limitar concorrência, usar `taskkill /T /F` no Windows (como `statusline-shim/src/chain.rs:110-131`) e definir `current_dir` neutro.

- [ ] **Mutex envenenado trava o keyring permanentemente**
  - Arquivo: `src-tauri/src/secrets_keyring.rs:60-62`
  - Problema: `self.gate.lock().map_err(...)` não recupera de poison (diferente dos demais mutexes do repo).
  - Ação: usar `unwrap_or_else(|e| e.into_inner())` no `Mutex<()>`.

- [ ] **Flyout pode ficar inacessível após 3 falhas de primeiro paint**
  - Arquivo: `src-tauri/src/flyout.rs:138-168`
  - Problema: após 3 reloads (18 s), `watch_first_paint()` encerra em silêncio e cliques seguintes na bandeja ficam presos em `state.deferred = Some(...)`.
  - Ação: registrar toast/erro visível e permitir nova tentativa em cliques subsequentes na bandeja.

### Coletores
- [ ] **Claude OAuth mantém `resets_at` expirado após refresh**
  - Arquivo: `crates/collector-claude/src/oauth/mod.rs:135-146`
  - Problema: `apply_primary()` atualiza `used_pct` sem limpar `existing.resets_at` expirado quando a nova resposta vem com `resets_at: None` (divergente de `cli/mod.rs:125-127`).

- [ ] **Antigravity descarta `Pool::Argon` e `Pool::Other(_)` no fallback `GetUserStatus`**
  - Arquivo: `crates/collector-antigravity/src/quota/status.rs:75-78`
  - Problema: `pool_windows` fixa `[Pool::Gemini, Pool::ClaudeGpt]`, omitindo pools extras quando `RetrieveUserQuotaSummary` retorna 404.

- [ ] **`collector-ollama` nunca marca `view.stale`**
  - Arquivo: `crates/collector-ollama/src/lib.rs:71-78`
  - Problema: preserva `resets_at` passados sem sinalizar `stale` quando todas as janelas já expiraram.

- [ ] **`collector-cursor` lê `XDG_CONFIG_HOME` direto do ambiente**
  - Arquivo: `crates/collector-cursor/src/path.rs:42-45`
  - Problema: no Linux, pode apontar para o perfil real mesmo com `AISM_HOME_DIR` definido.

### Frontend (média)
- [ ] **Focus trap e scrim no `DrawerShell`** — `src/home/DrawerShell.tsx:47-62`: cobrir foco que não está em `first`/`last`, incluir `summary` e `[tabindex]:not([tabindex="-1"])`, adicionar `tabIndex={-1}` no scrim e marcar o fundo como `inert`.
- [ ] **Suporte RTL (`ar`/`ur`)** — `src/home/useRovingTabs.ts:18-25` (espelhar `ArrowLeft`/`ArrowRight`), `src/styles/motion.css:6`, `src/home/home-motion.css:93`, `src/home/home-drawer.css:41` (`transform-origin` e `box-shadow` físicos).
- [ ] **Exportação CSV no histórico** — `src/home/HistoryBoard.tsx:48-59`, `src/home/historyCsv.ts:8-15`: filtrar pela janela selecionada, fazer escaping RFC 4180 e exibir feedback visual.
- [ ] **`useFlyoutHeight` perde observação se `scroller.firstElementChild` for substituído** — `src/app/hooks/useFlyoutHeight.ts:47-50`.
- [ ] **Cooldown de refresh invisível para mouse** — `src/App.tsx:198`, `src/home/Fly.tsx:50`: `blocked` hoje vai só para `<LiveRegion>`.

---

## 3. Bugs — Baixa prioridade

- [ ] **Limpeza de instaladores NSIS antigos (`data_dir/updates/signed-*`)** — `src-tauri/src/update/installer.rs:38-63`.
- [ ] **`UpdateManager` invoca `sink` segurando mutex** — `crates/app-core/src/update.rs:73-79`.
- [ ] **`LocalApi::drop` pode bloquear até ~1 s no backoff** — `crates/app-core/src/local_api/server.rs:147-156,190`.
- [ ] **Aritmética defensiva / `NaN`** — `crates/usage-model/src/status.rs:51,61`, `crates/app-core/src/history/ledger.rs:81,92,120`, `crates/collector-minimax/src/parse.rs:137-140`, `crates/collector-ollama/src/parse.rs:79`.
- [ ] **LiteLLM não faz `.trim()` na chave colada** — `crates/collector-litellm/src/lib.rs:67`.
- [ ] **DeepSeek descarta saldos negativos** — `crates/collector-deepseek/src/parse.rs:73`.
- [ ] **DeepInfra assume `months[0]` como mês atual** — `crates/collector-deepinfra/src/parse.rs:41-45`.
- [ ] **z.ai descarta janela inteira se unidade de duração for desconhecida** — `crates/collector-zai/src/parse.rs:78-85`.
- [ ] **Cursor ignora checagem de `exp` no JWT se não for numérico** — `crates/collector-cursor/src/jwt.rs:39-43`.
- [ ] **Mapeamento de erros in-band / gRPC**: Antigravity gRPC `8` (`resource_exhausted`) → `RateLimited` (`crates/collector-antigravity/src/quota/envelope.rs:35-49`); MiniMax/Moonshot retornam `BadResponse` genérico; Cursor `NeedsSetup` sem motivo.
- [ ] **Claude `wants_extras` bloqueado quando `!view.stale` falha** — `crates/collector-claude/src/lib.rs:101`.
- [ ] **`useSubscription`/`useAsyncAction` atualizam refs no `useEffect` passivo** — `src/app/hooks/useSubscription.ts:15-18`, `src/app/hooks/useAsyncAction.ts:20-22`.
- [ ] **Paleta: `<p className="nx-palette-empty">` dentro de `role="listbox"`** — `src/home/CommandPalette.tsx:100-101`.
- [ ] **`Onboarding.tsx`: exibir `read.error` e adicionar `aria-current="step"`** — `src/home/Onboarding.tsx:66-94`.
- [ ] **`QuotaSheet.tsx`: chave React `part.u || 'n'` sujeita a colisão** — `src/home/QuotaSheet.tsx:67-73`.
- [ ] **`useCommands` perde memoização a cada render de `AppBody`** — `src/App.tsx:159-170`.

---

## 4. Dívida técnica e drift de documentação

- [ ] **Caminho legado `ReadyView`** — `src/home/Panel.tsx:15` só delega a `HarnessPanel` quando `state !== 'ready'`. Restaurar exibição de `ClaudeLocked`, `HarnessFooter` e `Notices` (hoje escondidos dentro de `<details>` fechado em `src/home/InfoBoard.tsx:28-48`) ou migrar os testes para `QuotaSheet` e remover o legado.
- [ ] **Troca de idioma remonta toda a árvore `<Home key={locale} />`** (`src/App.tsx:193`), perdendo estado local da UI.
- [ ] **Quebrar `src-tauri/src/flyout.rs` (351 linhas)** para respeitar o limite de 300 linhas de `AGENTS.md`.
- [ ] **Atualizar `docs/ipc.md` e `src-tauri/src/commands.rs:1`** — comentário diz 16 comandos (são 20); `docs/ipc.md` omite `copilot` em `secret_status`/`set_secret`/`needs_setup` e omite `cursor`/`copilot` em `HarnessId::ALL`.
- [ ] **Centralizar `MANAGED_HEADERS` e `normalize_host()`** em `usage-support` (hoje duplicados em `crates/app-core/src/validate.rs`).

---

## 5. Novas features (roadmap priorizado)

### Quick wins (aproveitam infraestrutura existente)
- [ ] **Paleta de comandos (`Ctrl+K`) completa** (`src/home/paletteModel.ts`, `src/home/CommandPalette.tsx`):
  - Incluir fontes desativadas / `needs_consent` / `needs_setup` para abrir direto na configuração.
  - Adicionar refresh por provedor (suporte já existe em `PaletteInput.refresh`).
  - Atalhos para `History`, `Update`, alternar `cards`/`list` e trocar tema/densidade.
  - Renderizar cabeçalhos usando `GROUP_ORDER` (já exportado e sem uso).
  - Ajustar tipagem de `openSettings` para `SettingsSection | null`.
- [ ] **Progresso e erros completos do updater** (`src/components/shell/Footer.tsx`, `src/components/settings/UpdateSettings.tsx`):
  - Mostrar `%` e `downloadedBytes / totalBytes` durante download.
  - Exibir fase `error` no footer com botão para abrir configurações de atualização.
- [ ] **API local `GET /v1/history?harness=<id>`** (somente loopback, opcional, seguindo as mesmas regras de `Host`/sem CORS do `local_api`).
- [ ] **Evento `PaceRisk` nos Event Hooks** (`crates/app-core/src/hooks.rs:41`).
- [ ] **Onboarding fluido** (`src/home/Onboarding.tsx`): disparar leitura automática ao entrar no passo `verify` e respeitar preferência `% usado` vs `% restante`.
- [ ] **Polimento em `ProviderActions.tsx`**: focar botão de confirmação ao abrir reset e limpar estado `copied` após timeout.

### Features de produto (referência: `docs/competitive-benchmark.md`)
- [ ] **Múltiplas contas / pools lado a lado** + buckets secundários de `rateLimitsByLimitId` e `CODEX_HOME` no Codex.
- [ ] **Faixa de previsão / confiança e detecção de picos no Horizonte** (além da projeção linear pontual atual).
- [ ] **Hosts regionais** (endpoints China para Kimi, Moonshot, MiniMax e z.ai) configuráveis por fonte.
- [ ] **Custos e telemetria local de tokens** (separados da cota de assinatura) para provedores com logs locais.

---

## Ordem sugerida de execução

1. **PR 1 — Correções de alta prioridade no frontend** (foco/rascunhos, `UpdateSettings` Review, races em `useSettingsState`/`useAsyncAction`, `QuotaSheet` a11y, `useOverlays`, `useHistory`).
2. **PR 2 — Hardening Rust/Tauri & coletores** (`is_plain_local` em hooks, `atomic_write`, concorrência/kill de hooks, keyring mutex, watchdog do flyout, Claude OAuth `resets_at`, Antigravity `Pool::Other`, Ollama `stale`, Cursor `XDG_CONFIG_HOME`).
3. **PR 3 — Quick wins de UX** (`Ctrl+K`, updater progress/error, CSV do histórico, RTL, cooldown visível, Onboarding).
4. **PR 4 — Docs & dívida técnica** (`docs/ipc.md`, `flyout.rs` split, `MANAGED_HEADERS`/`normalize_host`, `ReadyView`/`Notices`).
5. **PR 5+ — Features de produto** (histórico na API local, `PaceRisk` hook, múltiplas contas/buckets, previsão com confiança, hosts regionais).
