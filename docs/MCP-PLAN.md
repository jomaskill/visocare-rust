# MCP server plan

Let a professional connect Claude Code to their VisoCare account and work in
plain language: add patients, record procedures, send signing links, read the
agenda and book visits.

Status: v1 steps 1 to 6 are built. Everything up to [Out of v1](#out-of-v1) is
v1; [v2](#v2-treatment-plans) adds treatment plans with facial markings.

## Flows v1 must support

1. **New patient, procedure and terms.** "Adicione a paciente Fulana, ela fez o
   procedimento X, gere os termos necessários." Creates the patient and the
   procedure, then returns the public signing links.
2. **Agenda.** "Me mostre a minha agenda" for today, a given day, a week or a
   month.
3. **Booking.** "Marquei um botox para sexta-feira 10:00 pra paciente Camila."
   Identifies the patient, asks for confirmation, then books.

## Architecture

```
Claude Code --HTTPS + bearer token--> POST /mcp --> token guard --> rmcp tools --> src/actions --> Postgres
```

- **SDK:** [`rmcp`](https://docs.rs/crate/rmcp/3.17.0/source/README.md), the
  official Rust MCP SDK, over streamable HTTP. Laravel for Rust 0.5 has no MCP
  server of its own.
- **Not `laravel-rust-mcp`:** version 0.1.3 is pinned to `laravel-rust =0.1.3`,
  its publisher is not an owner of `laravel-rust`, and the framework repository
  it links had no such crate when checked on 2026-12-24.
- **Not `laravel/mcp` in `../viso`:** it is official and has OAuth, but it would
  add features to the app being replaced.
- **Route:** `/mcp` in `src/routes/mcp.rs`, registered outside the `web` and
  `api` groups: no session or CSRF, and no `/api` prefix. A handler passes the
  request to `rmcp` with `Request::into_http()`.
- **No MCP sessions:** each request stands alone and gets a JSON answer, so any
  instance can serve it.
- **Application context:** `rmcp` runs tools in its own tasks, where Laravel's
  helpers panic and the client waits until it times out. `VisoCare::call_tool`
  restores the request's context and turns a panic into an error. Every tool
  goes through it.
- **Host check:** `rmcp` accepts only the host in `APP_URL` and loopback ones.
- **On by default:** `MCP_ENABLED=false` removes the route and the Settings
  section. Nothing reaches Claude until a professional creates a token.
- **Shared rules:** booking, patient and procedure rules live in HTTP handlers
  that return redirects. Move them to `src/actions/` as each tool needs them,
  so the web pages and MCP follow the same rules.

## Authentication

- The user creates a token in Settings, confirming their password. Only its hash is stored, with scopes,
  expiry, last use and revocation.
- A `RequestGuard` resolves the token to a `User` and rejects accounts with
  `disabled_at` set on every call.
- The user always comes from the token, never from tool input. Every query is
  limited to that user's records.
- Settings calls a token a "chave de acesso" and shows where to paste it, so
  connecting needs no terminal:
  - **Claude app:** its
    [custom connector form](https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp)
    takes the address and the token as an API key. It needs a public HTTPS
    address. On a team account every member would share the token, so the steps
    ask for a personal one.
  - **Claude Code and Codex:** a ready-made message that asks the app to add the
    server to its own settings. The token passes through that chat.
  - **Other apps:** the address, the token and the header value.
- OAuth sign-in is out of v1: it means building an authorization server.

```bash
claude mcp add --transport http visocare https://YOUR-DOMAIN/mcp --header "Authorization: Bearer YOUR_TOKEN"
```

## Tools

| Tool | Kind | Does |
| --- | --- | --- |
| `search_patients` | read | Finds the user's active patients by name, with enough detail to tell namesakes apart; without a name, lists them all |
| `get_agenda` | read | Visits between two dates, with expected returns and unlinked Google events listed separately; marks patients with pending terms |
| `get_patient_documents` | read | Each document as signed, pending or missing data |
| `create_patient` | write | Creates a patient; warns first when a similar name exists |
| `complete_patient_identity` | write | Adds a missing CPF, birth date or address |
| `book_appointment` | write | Books by `patient_id`, never by name; returns clashes and pending terms |
| `record_procedure` | write | Records a procedure and links it to a visit |
| `prepare_service_contract` | write | Saves the contract draft and returns its figures as stored; creates no link |
| `create_signing_links` | write | Returns public signing links for pending documents |

### Tool rules

- **Search:** names match without accents or capitals. Namesakes are told apart
  by a masked phone, the last procedure and the next visit; birth dates stay
  out, since they help open a signing link. Without a name the search lists every
  active patient, 20 to a page with the total, so Claude has no reason to guess
  at names.
- **Dates:** tools take explicit dates in the clinic's timezone and answer with
  the weekday, so "sexta-feira" is checked before anything is saved.
- **Booking:** a clash or a pending term warns and never blocks. The booking
  form requires a duration; Claude proposes 60 minutes when none is given.
  `book_appointment` also takes the patient's name and the weekday, and refuses
  when either disagrees with the id or the date. The name also lets the
  professional read what Claude Code asks them to approve.
- **Adding a patient:** refused while a patient with a similar name exists, until
  the professional says it is somebody else. The same CPF on two patients is not
  checked, as on the patient form.
- **Completing a patient:** only fills blank fields. A value that differs from the
  one on file is refused and has to be changed in VisoCare. It takes no
  `request_key`, as repeating it changes nothing.
- **Recording a procedure:** this creates a walk-in visit unless an existing one
  is passed. When the patient has a visit that day with no procedure, the call is
  refused until Claude passes that visit or the professional says it was another
  one. A day still to come is refused: that is a booking.
- **Retries:** a repeated write must not create a second record. See
  `request_key` in [Tables](#tables).

## Documents

| Level | Document | When | Needs |
| --- | --- | --- | --- |
| Patient | Anamnese | Before the first appointment | CPF and birth date for a link |
| Patient | Autorização de Uso de Imagem | Before the first appointment | CPF and birth date for a link |
| Patient | Contrato de Prestação de Serviços | When the user asks | CPF, birth date, address, procedures, sessions, total and payment method |
| Procedure | Termo de consentimento | Every procedure except "Outro", which has no term | CPF and birth date for a link |

- `create_signing_links` covers the pending patient terms and every pending
  consent term, or only one procedure's when asked. It skips signed documents,
  reuses live links and names the contracts it left out.
- Asking for a patient's links is the go-ahead: Claude doesn't ask again once it
  is clear which patient is meant.
- The links go to the professional, who sends them. No delivery is recorded, as
  VisoCare can't see how they were sent.
- Links last 7 days.
- Links are refused while CPF or birth date is missing, unless
  `SIGNATURES_REQUIRE_CHALLENGE_DATA` is off. Keep that rule.
- `book_appointment` reports pending terms but creates no links until the user
  agrees.

### Service contract

The figures are approved before any link exists:

1. Claude collects the procedures, sessions, total and payment method, and any
   missing patient data.
2. Claude shows the figures and the user approves them.
3. `prepare_service_contract` saves the draft and returns the stored figures.
4. The user confirms and `create_signing_links` creates the link for that draft.

Rules:

- Never guess a figure. A price comes from the user, or from a recorded
  procedure shown to the user first.
- Use `prepare_draft`, not `prepare_for_remote_signing`, which also issues the
  link.
- `prepare_draft` rewrites the unsigned draft in place, so a link already sent
  would show the new figures. When a live link exists, stop and warn first.
- When the contract is already signed, say so. Prepare a new version only when
  the user asks for one.
- `create_signing_links` includes a contract only when asked for that draft.

## Confirmation

The server cannot prove that the user said yes in chat. Claude Code's tool
approval prompt is the real gate, so write tools should not be set to "always
allow". Server instructions tell Claude to show a summary before each write.

## Privacy

- Tool results reach Anthropic, and this is health data under the LGPD. Check
  the legal basis and Anthropic's data terms before using real patients.
- Tools never return CPF, address, notes, anamnese answers or photos. A CPF
  typed in chat still reaches Anthropic; it can be filled in on VisoCare
  instead.
- A signing link is a credential: anyone holding it can open it, though signing
  has an identity check.
- Every authenticated tool call is logged, without its arguments or results.

## Tables

Status: approved on 2026-12-24.

Two new tables. No existing table gains or loses a column.

**Ownership.** The PHP app owns the schema and `migrate` is a no-op in
production today. These tables would be the exception: this app owns them, and
its migrations create them in production. They still check `has_table` first.
Step 2 records the exception in `AGENTS.md`. The `mcp_` prefix keeps them clear
of `personal_access_tokens`, the name Laravel Sanctum uses.

### `mcp_tokens`

One row per token a user creates in Settings.

| Column | Type | Null | Notes |
| --- | --- | --- | --- |
| `id` | id | no | |
| `user_id` | foreign id, `users` | no | Indexed; cascades on delete |
| `name` | string(100) | no | The user's label, such as "MacBook" |
| `token_hash` | char(64) | no | Unique; SHA-256 of the token, which is shown once and never stored |
| `token_hint` | string(4) | no | Last four characters, to tell tokens apart |
| `scopes` | json | no | `["read"]` or `["read", "write"]` |
| `expires_at` | timestamp | no | 90 days by default; every token expires |
| `last_used_at` | timestamp | yes | |
| `revoked_at` | timestamp | yes | Revoking keeps the row, so the log still names the token |
| `created_at`, `updated_at` | timestamps | yes | |

The token is long and random, so a plain SHA-256 is enough; it needs no
password hashing.

### `mcp_calls`

One row per authenticated tool call.

| Column | Type | Null | Notes |
| --- | --- | --- | --- |
| `id` | id | no | |
| `user_id` | foreign id, `users` | yes | Set to null on delete |
| `mcp_token_id` | foreign id, `mcp_tokens` | yes | Indexed; set to null on delete |
| `tool` | string(64) | no | |
| `status` | string(20) | no | `ok`, `refused` or `failed` |
| `error_code` | string(64) | yes | A fixed code, never a message that could hold patient data |
| `patient_id` | foreign id, `patients` | yes | Indexed; set to null on delete. Only for calls about one patient |
| `patient_count` | integer | yes | How many patients a list returned |
| `record_type` | string(64) | yes | What a write created or changed |
| `record_id` | unsigned big integer | yes | |
| `request_key` | string(64) | yes | Stops a retry from writing twice |
| `duration_ms` | integer | yes | |
| `ip_address` | string(45) | yes | Same size as `signing_link_issuances` |
| `user_agent` | string(512) | yes | Same size as `signing_link_issuances` |
| `created_at` | timestamp | no | Indexed; rows are never updated by the app |

Indexes: unique (`user_id`, `request_key`) and (`user_id`, `created_at`).

Rules:

- **Never stored:** tool arguments, results, names, CPF, search terms or signing
  URLs.
- **Writes:** a successful write and its log row share one transaction, so no
  change goes unlogged.
- **Retries:** `create_patient`, `book_appointment` and `record_procedure`
  require a `request_key`; `create_signing_links` doesn't, as repeating it gives
  the same links. A repeated key returns the record already created.
  Refused and failed calls leave it null, so they can be tried again. This
  catches a resent call, not Claude making a new call with a new key. The key
  is stored hashed, as Claude could put a name in one, and a key sent again
  with a different request is refused.
- **Rejected tokens** have no user, so they go to the application log and the
  rate limiter instead.
- **Patient erasure** clears `patient_id`. `purge` must also clear
  `record_type` and `record_id`, which are not foreign keys.

**Known limit.** `get_agenda` and `search_patients` record how many patients
they returned, not which ones. The log therefore cannot list every patient whose
data was read. Recording that needs a third table with one row per patient per
call.

### Retention

A nightly command deletes calls older than 12 months, and tokens 12 months after
they expire or are revoked. Twelve months is a proposal, not a legal
requirement; confirm it in the privacy review.

## v1 build order

One PR per step, each on its own branch from `main`.

1. [x] `/mcp` endpoint with `rmcp` and a `whoami` test tool, local only
2. [x] Access tokens, Settings screen and call log
3. [x] `search_patients`, `get_agenda` and `get_patient_documents`
4. [x] `book_appointment`
5. [x] `create_patient`, `complete_patient_identity` and `record_procedure`
6. [x] `create_signing_links` for patient and procedure terms
7. [ ] `prepare_service_contract` and its link

## Open decisions

- **New production tables: approved on 2026-12-24.** See
  [Tables](#tables).
- **Privacy review (before real patient data).** See [Privacy](#privacy).

## Out of v1

Signing on anyone's behalf, prepaid contracts, withdrawal terms, treatment
plans (see v2), photos, deleting or archiving, account security, admin and
OAuth.

## v2: treatment plans

Let a professional build an orçamento visual in conversation, then see and
adjust the facial markings without leaving the chat.

> **Doctor:** Monta um plano pra Camila: 20U de botox na testa e 1ml nos lábios
>
> **Claude:** opens the face with both markings, prices and total
>
> **Doctor:** drags markings, changes quantities, taps Salvar
>
> **Claude:** Rascunho salvo. Quer o link para a paciente?

### Where it runs

The interactive view is an
[MCP App](https://modelcontextprotocol.io/extensions/apps/overview.md): a tool
points at a `ui://` HTML resource and the client shows it in a sandboxed iframe.
Support as documented on 2026-12-24:

| Client | Iframe | What the doctor gets |
| --- | --- | --- |
| Claude chat on web, desktop, iOS and Android | [Yes](https://claude.com/docs/connectors/interactive.md) | Marking pad in the conversation. **Main target** |
| Claude Code in the terminal | Not listed as supported | Text summary and a link to the plan editor |
| Code tab in the desktop app | Not documented; test it | Same link until proven otherwise |

Every tool must work without the iframe: its text result carries the services,
quantities, prices, total and the link to `/treatment-plans/{id}/edit`, which
needs a VisoCare login.

### Tools

| Tool | Kind | Does |
| --- | --- | --- |
| `list_treatment_plans` | read | The user's plans, by patient or status |
| `show_treatment_plan` | read | One plan; opens the view where supported |
| `create_treatment_plan` | write | Saves a draft from services placed on named face regions |
| `update_treatment_plan` | write | Saves changes made in chat or in the view |
| `create_treatment_plan_link` | write | Returns the patient's public link, only when asked |

### Rules

- **Server decides the total.** Reuse `face_markers::normalize` and
  `face_markers::total`; never accept a total from Claude or the view.
- **Prices** come from the user or their service catalog, and are shown before
  saving. Never guess one.
- **Placement.** Claude names a region (testa, glabela, lábios) and the server
  maps it to a point on the standard face drawing. Claude never sends
  coordinates of its own. The professional reviews and adjusts them. A clinician
  must check the region map.
- **Drafts.** A new plan is always a draft. Claude cannot mark one approved.
- **Lost edits.** An update made from an old copy of the plan is refused rather
  than overwriting newer changes.
- **Drawing only.** The first release shows the standard drawing, never the
  patient's photo. A plan with a photo opens through the editor link. Photos
  wait for the privacy review.

### The view

- Reuse `resources/js/components/treatment-plans/face-marking-pad.tsx`, which
  takes its data through props, in its own small build served by the MCP server.
- Do not embed the VisoCare site in an iframe. For custom connectors that is
  [limited to some organizations](https://claude.com/docs/connectors/building/mcp-apps/embedded-sites.md).

### Signing in from the Claude app

A v1 token can be entered as the request header of a
[custom connector](https://claude.com/docs/connectors/building/authentication.md).
On Team and Enterprise plans every member would share that one token, and so act
as the same VisoCare user. Do not support those plans until OAuth exists.

### v2 build order

Starts after v1. One PR per step.

1. [ ] Test: `rmcp` serves a trivial MCP App to the Claude app, and the Code tab
       is checked. `rmcp` has general metadata and extension types but no
       ready-made MCP Apps support that we found
2. [ ] `list_treatment_plans` and `show_treatment_plan`, text and editor link
3. [ ] Read-only view of a plan in the Claude app
4. [ ] Region map, `create_treatment_plan` and `update_treatment_plan`
5. [ ] Editing and saving in the view
6. [ ] `create_treatment_plan_link`

If step 1 fails, steps 2, 4 and 6 still work through the editor link.

### v2 open decisions

- **OAuth**, needed before Team and Enterprise plans or a public connector.
- **Patient photos** in the view, after the privacy review.
