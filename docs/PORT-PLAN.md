# VisoCare port plan

The inventory of the Livewire app (`../viso`) and the order in which it becomes
this one. Read [AGENTS.md](../AGENTS.md#porting-from-the-livewire-app) first —
it holds the rules that make a port safe against the live database.

## How to use this file

- **One piece per branch.** A piece is a few hours of work: one screen slice, or
  one foundation. If a piece needs more than ~600 lines of new code, split it
  and add the sub-pieces here.
- **Check the dependencies before starting.** Every piece lists what must exist
  first. If a dependency is not `done`, either port it first or pick another
  piece — don't stub it and move on.
- **Read the source, don't guess.** Blade views, Livewire components and Flux
  stubs under `../viso/vendor/livewire/flux/stubs` are the source of truth for
  markup, classes and copy.
- **Mark the piece `done` here in the same commit** that finishes it.
- **Verify before committing:** `cargo fmt --check`, `cargo clippy
  --all-targets`, `cargo test`, `npm run types:check`, `npm run check`.

Status legend: `done` · `next` · `todo` · `spike` (unknown, needs
investigation before it can be estimated).

## Done so far

| Piece | What landed |
| --- | --- |
| Landing page | `/`, `/privacidade`, waitlist signup with honeypot, time-trap, dedup, throttle |
| Login | `/login`, `/logout`, session guard, login throttle, founder seeder |
| App shell | Sidebar, mobile header, bottom tab bar, account dropdown |
| shadcn/ui | dropdown-menu, dialog, tooltip, sonner, button on the VisoCare palette |
| Settings · Perfil | Professional data, electronic-terms acceptance, signature pad |
| Settings · Segurança — senha | Password change with current-password check, production strength rules |
| Settings · Plano | Plan badge from `beta_tester_at` and Spatie plan roles; `roles` + `model_has_roles` tables |
| Password reset | `/forgot-password`, `/reset-password/{token}`, pt-BR reset e-mail, shared auth layout |
| F1 · Patient model | `patients`, `patient_contacts`, `Patient::for_user`, slugs, contract/challenge/age helpers |
| F3 · Procedure models | `procedures`, `procedure_photos`, `procedure_returns`; `ProcedureCategory` (labels, lifespans), `PaymentMethod`, `PhotoLabel`, BRL price formatting |
| Patients · listing | `/patients` with search, archived view, follow-up badge, pagination; Painel/Pacientes nav links |
| Patients · new patient | Modal with shared identity fields, CEP autofill via ViaCEP, CPF/CEP/phone masks |
| Patients · row actions | Contact log modal (`patient_contacts`, moves the patient to *Aguardando resposta*), *Mudar estado* follow-up menu, WhatsApp link from `support::whatsapp` |
| Patients · show page | `/patients/{patient}` with identity header, WhatsApp shortcut and the procedure timeline (category, price, date, photo counts); list rows open it |
| Patients · contacts panel | Contact history on the patient page: log, rewrite and delete entries; deleting falls back `last_contacted_at` to the newest one left |
| Patients · edit patient | "Editar Dados" modal on the patient page, sharing the new-patient form; new patients now land on their page |
| Patients · delete procedure | Timeline entry menu with an "Excluir Procedimento?" confirmation; photos and returns go with it through the foreign-key cascade |
| F2 · Object storage | `r2` (photos) and private `r2-docs` (signed documents) disks from the `R2_*` variables, local folders without them; `support::storage` keeps the PHP folder layout, shrinks photos to 1600 px JPEG, hands out 60-minute photo links and archives signed PDFs without a URL |
| Patients · photo upload | Inline panel under each timeline entry (and the *Fotos* shortcut for the newest procedure): stage photos, label each one, save the batch to `r2`; a photo that fails is logged and skipped |
| Patients · photo gallery + comparison | Before/after hero on each timeline entry, a full-screen gallery filtered by label (arrows, swipe, thumbnails) and a drag-to-compare slider; photos are shown through 60-minute links |
| F8 · Service catalogue | `service_catalog_items` and `ServiceCatalogItem` with the twelve-item default catalogue at zero price; `seed_defaults_for` only fills an empty catalogue, and `catalog:seed-defaults [--dry-run]` backfills professionals who have none |
| Settings · Catálogo de Serviços | `/settings/catalog`: add, edit and remove services with a right-to-left BRL price input; prices are read from pt-BR amounts by `support::money::cents_from`. The return-intervals section of the same PHP page stays with 2.6 |
| Email verification | `/email/verify` notice, throttled resend with the pt-BR e-mail, signed `/email/verify/{id}/{hash}` link; nothing is gated, as in PHP, whose `User` is not `MustVerifyEmail` |
| 10.1 · Purge stale leads | `leads:purge-stale [--dry-run]`, scheduled nightly at 04:10 without overlap: erases `novo` leads older than 12 months and `convidado` leads whose invite expired more than 6 months ago, reporting counts only |
| SEO · sitemap + robots | `/sitemap.xml` (landing and privacy only) and `/robots.txt` with the PHP allow/disallow list, served outside the `web` group with public one-hour cache headers and an ETag |
| 7.4 · Treatment plan list | `treatment_plans` and `TreatmentPlan`; `/treatment-plans` with search by patient or title, status filter, empty states and 15-row pages; row menu to duplicate, move the status along, copy the WhatsApp message and remove; Orçamentos nav link. Novo orçamento, opening a plan, its PDF and its public link wait for 7.5–7.8 |
| Procedures · photos step | 3.2: the new-procedure wizard stages photos with labels and stores them on `r2` when the procedure is saved |
| Procedures · edit | 3.5: `/patients/{patient}/procedures/{procedure}/edit` with the details, adding photos and removing a photo with its file |
| F9 · Return projection | `user_return_intervals` and `UserReturnInterval`; `support::returns` projects each patient's next return per category from the newest procedure, with the professional's own intervals or the category defaults |
| Settings · return intervals | 2.6: the intervals section of `/settings/catalog`, with the impact preview (patients already booked are left out) |
| Patients · archive | 2.8 (archive only): "Arquivar" on the record page |
| Procedures · return step | 3.4: the wizard previews the expected return date |
| Procedures · returns list | 3.6: a "Retornos" panel on each procedure card to log, edit and remove follow-up returns |
| 5.1 · Appointment models | `appointments` and `appointment_removals` with `Appointment` (outcomes, untimed visits, Google flags) and `Patient::without_upcoming_appointment` |
| Bug report | 8.6: report a bug from the app with an optional screenshot archived to storage; list and remove your own reports |
| Statistics | 7.9: `/statistics`, the yearly procedures report, with the Relatórios nav link |
| Before/after gallery | 3.7: `/gallery` ("Documentação fotográfica"): each procedure's Antes, Marcação and Depois slots with a completeness status, search and filter |
| F5 · Signature core | `signature_events` (append-only in the model) and `pending_signatures`; PHP-identical content hash, verification codes, QR code, archiver; terms texts and versions |
| F7 · Two-factor | TOTP setup, recovery codes and the `/two-factor-challenge` login step, reading and writing Fortify's encrypted columns; 1.2 Segurança section with password confirmation |
| Patients · follow-up panel | 2.4.5: next-contact date and status panel on the record page |
| F10 · Invitations | `invitations` and `Invitation` (PHP query key kept), WhatsApp message and phone helpers, the `InviteLink` mail. Minting the signed link comes with 8.4 |
| 9.1 · Admin role | `User::is_admin`, `AdminPolicy`, the `ensure_user_is_admin` middleware, `isAdmin` shared prop and the admin navigation (links come with 9.2/9.3) |
| 5.2 · Day agenda | The dashboard's day timeline with `?dia=` arrows and the next-day list (which PHP has but does not mount), built on `support::scheduling` |
| 5.3 · Appointment form | Book and edit dialog (`POST /appointments`, `PUT /appointments/{appointment}`), live overlap check, patient search; "Agendar" on the record page. Not yet mounted on the dashboard or agenda |
| 5.6 · Agenda grid | `/agenda?view=week|next_30_days&offset=`: week time grid and 30-day grid with appointments and projected returns; `support::scheduling` holds the calendar math |
| 1.6 · Delete account | `DELETE /settings/account` only, refused while patients' signed records are inside their retention period. No button: PHP never mounts its modal |
| Procedures · new procedure (details) | `/patients/{patient}/procedures/create` wizard with the details step (title, category, date, price, payment, paid switch, notes) and a summary step that saves; blank titles fall back to the category, saving resets the patient to *A contatar*; prices read with `support::money::cents_from` and typed in the shared `formatMoney` BRL mask; "Proc.", empty-state and list-row entry points |
| 4.1 + 4.14 · Signature recording | `support::signatures::evidence::record` and `record_co_signature` write the append-only evidence; `integrity::verify` re-hashes archived documents, and `signatures:verify` runs it nightly at 03:30 (mismatches log at `error`) |
| 4.12 · Public verification | `/verificar/{code}`: the signed record with masked names, signers, provenance and integrity, `410` for an erased patient, `404` for an unknown code, hidden from robots, throttled to 20 a minute |
| 5.4 · Confirm, outcome, undo | `POST`/`DELETE /appointments/{appointment}/confirmation` and `/outcome` on the agenda cards, with status pills and undo; visits are flagged for Google sync, which nothing exports yet |
| 5.7 · Drag to move | `POST /appointments/{appointment}/moves` with `calendar-drag.tsx` on the week grid |
| 7.5 · Create plan | `/treatment-plans/create` (and `?paciente=`) with the face marking pad from `support::face_markers`; the background photo goes to `r2` through `storage::upload_treatment_plan_background` |
| 8.4 · Invite registration | `/convite` behind `ValidateSignature`, accepting links the PHP app signed; beta role, electronic terms, default catalogue and the invited lead linked. `Invitation::signed_url` mints links both apps accept. The Slack notice for new accounts is in #59; there is no `uncompromised()` password check |
| 9.2 + 9.3 · Admin user and lead lists | `/admin/users` with suspension and beta-tester toggles (a suspended account can no longer log in) and `/admin/leads` with the status filter |
| 2.8 + 10.2 · Erasure | `actions::erasure::purge` and `patients:purge-expired [--dry-run]` (run by hand, not scheduled): archived PDFs deleted, a `patient_erasures` tombstone, evidence and patient rows removed. Patients with Google Calendar events are refused until 5.10 can delete those events |
| 4.2 · Agreements hub | `/patients/{patient}/agreements` ("Docs" on the record page): patient terms, one consent per procedure, clinic contracts with nested prepaid contracts, superseded versions; unsigned prepaid contracts can be deleted |
| 4.9 · Signing links | `signing_link_issuances` and `SigningLinkIssuance`; links to `/assinar/{type}/{modelId}` signed as Laravel signs them, reused while alive, delivery channel kept; issue/refresh/delivery endpoints and the `<SigningLinkShare>` widget. The `signature_events.link_issuance_id` foreign key stays with production (it is an alter in PHP) |
| 4.13 · Signed document download | `/assinar/documentos/{ulid}/baixar` (signed, 10 a minute) streams the archived PDF after checking its hash and size |
| 5.5 · WhatsApp confirmation | Next-day cards open the wa.me confirmation message; `POST /appointments/{appointment}/whatsapp-opening` records the opening |
| 5.8 · Procedure ↔ appointment | Recording a procedure links it to its visit (or creates an attended one, flagged for Google sync); "Registrar procedimento" on the agenda cards |
| 7.6 · Edit plan | `/treatment-plans/{plan}/edit` with the marking pad, photo swap/removal and server-side repricing; "Editar" and "Copiar link" on the list. "Gerar link" (minting `public_token`) still to port |
| 7.7 · Public plan view | `/orcamento/{token}`, no login: markings over a short-lived photo link, services by phase, the interest confirmation |
| 9.4 · Invite a lead | "Gerar convite" / "Reenviar convite" on the lead list: stamps the lead, reuses the latest invitation, mails the signed link in one transaction |
| 9.6 · Network diagnostics | `/admin/rede`: resolved IP against `CF-Connecting-IP` with the forwarded headers and a verdict. Its trusted-proxy line still shows the framework's old rule, not `TRUSTED_PROXIES` |
| Trusted proxies | `TRUSTED_PROXIES` read as in PHP (`cloudflare` expands to its ranges, default `cloudflare`); set it on the Rust app's Cloud environment to the PHP value |
| 4.3 · Image authorization | `/patients/{patient}/agreements/image-authorization`: the form, live preview and in-clinic signing (`support::patient_agreements::sign`: versioning, supersede chain, minors and guardians); shared agreement page components for 4.4–4.8. Signing needs F4: until the renderer is wired it refuses before writing anything |
| 6.1 + 6.3 · Dashboard panels | Pendências (overdue returns, unsigned documents, open budgets) and Oportunidades (returns in the next 30 days, booked from the card) on `/inicio` |
| 7.1 · Document centre | `/documents`: one card per active patient with terms, prepaid contracts and signable procedures, pending first, search and filter in the URL |
| 9.5 · WhatsApp invite | `/admin/invitations/{invitation}/whatsapp` from the user list's sent invites |
| 3.3 · Face marking (first slice) | The marking pad on the new-procedure wizard and the edit page, saved to `procedures.markers` as `SaveProcedureMarking` does; legacy rasters shown as an image layer |
| WhatsApp links | `wa.me` text encoded as PHP's `rawurlencode` |
| 2.1.1 · Patient list filters | Docs pendentes, Retorno em atraso (most overdue first), Com orçamento, Procedimento recente and Sem atividade recente on `?filtro=`, with return, docs, last-visit and budget badges |
| 3.3 · Legacy face drawings | `procedures:migrate-face-drawing [--dry-run]` wraps old `face_drawing_data` rasters as an image layer in `procedures.markers`; run by hand at cut-over, dry run first, from one app only |
| 4.4 · Anamnese | `/patients/{patient}/agreements/anamnese`: the questionnaire pre-filled from the current version, preview and in-clinic signing, Livewire's `form_data` shape |
| 4.5 · Service contract | `/patients/{patient}/agreements/contrato-servicos`: CPF/address card, prepared draft with its signing link, in-clinic signing; a draft over a signed contract is the next version and supersedes it. Shared contract helpers for 4.6 and 4.7 |
| 4.8 · Procedure agreement | `/procedures/{procedure}/agreement`: the 12 per-category terms with the face marking drawn read-only, in-clinic signing with supersede |
| 4.10 + 4.11 · Public signing (image authorization) | `/assinar/{type}/{id}` step by step through signed per-step URLs, progress in the session; identity challenge (challenge, mixed, declare; 5 failures per 10 minutes), guardians for minors, link consumed on signing. Other document types answer 404 until their form step is added |
| 6.2 + 6.4 · Calendar period and day detail | On `/agenda` (where PHP renders them): period arrows tested, and the full day modal at `?detalhe=` with appointment cards and "Agendar retorno" |
| 7.2 · Share links | Copy/WhatsApp link buttons on `/documents` and the patient's agreements page; `POST /documents/signing-links`. No revoke, as in PHP |
| F6 + 8.3 · Google client and sign-in | `support::google` (OAuth with PKCE, token refresh, Calendar v3 calls), `oauth_identities` and `google_calendar_connections` with PHP-readable encrypted tokens; `/auth/google/*` sign-in with verified-e-mail linking and the 2FA challenge |
| F4 wiring · PDFs | Signed documents, prontuário, document printing and the plan PDF render through Chromium; refusal tests pin `CHROMIUM_PATH` to a missing binary |
| 4.6 + 4.7 · Withdrawal and prepaid contract | In-clinic pages and public signing by link; the prepaid contract needs the professional's signature first and records both signers |
| 4.10 · Public signing (all types) | Anamnese, procedure, service contract, withdrawal and prepaid contract steps; drafts only issue a link when the patient can be challenged |
| 1.3 + 1.4 + 5.9 · Google settings | Google account link/unlink on Segurança, calendar connection and choice on Integrações |
| 5.10–5.12 · Google Calendar sync | Export after every change, import with sync tokens and unlinked slots, push channels with `/webhooks/google-calendar`, per-minute due sweep and hourly renewal. Only one app should run the sync against the shared database |
| Agenda · booking shortcuts | Booking form from the agenda and patient rows |
| 10.4 · Launch readiness | `landing:check-launch`: PHP's five checks plus Chromium, challenge data, minors mode, proxies and storage disks |

---

## 1. Feature inventory

What the PHP app does today, by domain. Paths are relative to `../viso`.

### 1.1 Public surfaces

| Feature | Source | Notes |
| --- | --- | --- |
| Landing page | `resources/views/landing.blade.php` | ported |
| Privacy policy | `resources/views/privacidade.blade.php` | ported |
| Waitlist signup | `Http/Controllers/JoinWaitlistController` | ported |
| Public signing | `Livewire/PublicSign` (651 lines) | signed URL, identity challenge, guardian flow |
| Signature verification | `Http/Controllers/Signatures/VerifyController` | `/verificar/{code}`, public integrity check |
| Signed document download | `Http/Controllers/Signatures/DownloadSignedDocumentController` | signed URL, short-lived |
| Public treatment plan | `Livewire/TreatmentPlans/PublicView` | `/orcamento/{token}` |
| Invite registration | `Livewire/Auth/InviteRegister` | signed URL, creates the professional |
| Sitemap / robots | `Http/Controllers/Seo/*` | cached headers |

### 1.2 Authentication

| Feature | Source |
| --- | --- |
| Login / logout | Fortify + `pages/auth/login.blade.php` — ported |
| Password reset | Fortify views `pages/auth/{forgot,reset}-password` — ported |
| Email verification | `pages/auth/verify-email` |
| Two-factor challenge | `pages/auth/two-factor-challenge`, `settings/⚡two-factor-setup-modal` |
| Password confirmation | `pages/auth/confirm-password` |
| Google sign-in | `Actions/Auth/AuthenticateWithGoogle`, `Services/GoogleOAuth`, `oauth_identities` |
| Google account linking | `Actions/Auth/{LinkGoogleAccount,UnlinkGoogleAccount,LinkGoogleAccountByVerifiedEmail}` |

### 1.3 Patients

| Feature | Source |
| --- | --- |
| Patient list, search, filters | `Livewire/Patients/Index` |
| Create / edit patient | `Patients/Index::savePatient`, `Patients/Show::saveEdit` |
| Patient record page | `Livewire/Patients/Show` (384 lines, 676-line view) |
| Follow-up status | `Actions/Patients/UpdatePatientFollowUp`, `PatientFollowUpStatus` |
| Contact log | `Livewire/Patients/Contacts`, `Actions/Patients/{Record,Update,Delete}PatientContact` |
| Return intervals | `Actions/Patients/{SaveReturnIntervals,PreviewReturnIntervalImpact,ResetFollowUpCycle}` |
| Archive + erasure | `Actions/Patients/{ArchivePatient,PurgePatientRecords}`, `patient_erasures` |
| Prontuário (PDF) | `Livewire/Patients/Prontuario`, `Support/Rendering` |
| CPF audit | `Actions/Patients/AuditPatientCpfs`, `Console/Commands/AuditPatientCpf` |

### 1.4 Procedures and photos

| Feature | Source |
| --- | --- |
| New procedure (multi-step) | `Livewire/Procedures/Create` (307 lines, 329-line view) |
| Edit procedure | `Livewire/Procedures/Edit` |
| Photo upload + labels | `Patients/Show::uploadPhotos`, `PhotoLabel`, `procedure_photos` |
| Face marking | `Actions/Procedures/SaveProcedureMarking`, `resources/js/face-marking-engine.js` (44 KB), `Support/Documents/FaceMarkerModel` |
| Before/after gallery | `Livewire/Gallery/BeforeAfter` (282 lines, 424-line view) |
| Returns | `Livewire/Procedures/Returns`, `procedure_returns` |
| Procedure agreement | `Livewire/Procedures/Agreement`, `procedure_agreements` |

### 1.5 Agreements and signatures

| Feature | Source |
| --- | --- |
| Agreements hub | `Livewire/Patients/Agreements/Hub` |
| Anamnese | `Agreements/Anamnese` |
| Image authorization | `Agreements/ImageAuthorization` |
| Service contract | `Agreements/ContratoServicos` |
| Prepaid contract | `Agreements/ContratoPagamentoAntecipado` (433 lines) |
| Withdrawal / interruption | `Agreements/DesistenciaInterrupcao` |
| Signing core | `Actions/Signatures/*` (14 actions), `Support/Signatures/*` |
| Signing links | `Actions/Signatures/{IssueSigningLink,OpenSigningLink,ConsumeSigningLink}`, `signing_link_issuances` |
| Identity challenge | `Actions/Signatures/{ConfirmSignerIdentity,DeclarePatientIdentity}`, `IdentityChallengeOutcome` |
| Archiving + integrity | `Support/Signatures/{DocumentArchiver,ContentHash,DocumentIntegrity}`, `Actions/Signatures/VerifyArchiveIntegrity` |

### 1.6 Agenda

| Feature | Source |
| --- | --- |
| Calendar | `Livewire/Agenda`, `Livewire/Dashboard` (466 lines), `resources/js/calendar-drag.js` |
| Appointment form | `Livewire/Scheduling/AppointmentForm` |
| Today / tomorrow lists | `Livewire/Scheduling/{TodayAgenda,TomorrowList}` |
| Confirm / outcome | `Actions/Scheduling/{ConfirmAppointment,RecordAppointmentOutcome,Undo*}` |
| Move appointment | `Actions/Scheduling/{MoveAppointment,FindOverlappingAppointment}` |
| WhatsApp confirmation | `Support/Messaging/WhatsAppLink`, `Actions/Scheduling/RecordWhatsAppOpened` |
| Google Calendar sync | 25 actions under `Actions/Scheduling`, 7 jobs under `app/Jobs`, `google_calendar_connections`, `unlinked_google_slots`, webhook controller |

### 1.7 Documents, plans, reports

| Feature | Source |
| --- | --- |
| Document centre | `Livewire/Documents/Index`, `Actions/Documents/ListPatientDocuments` |
| Document printing | `Http/Controllers/Documents/PrintController` |
| Share links | `Actions/Documents/AuthorizeShareLink`, `resources/js/signing-link-share.js` |
| Treatment plans | `Livewire/TreatmentPlans/{Index,Create,Edit,PublicView}` |
| Plan PDF | `Http/Controllers/TreatmentPlans/PdfController`, `Support/Rendering/TreatmentPlanPdf` |
| Statistics | `Livewire/Statistics/Index`, `Actions/Statistics/SummarizeProcedureYear` |
| Bug reports | `Livewire/Reports/BugReportForm`, `bug_reports` |
| Guided tour | `Livewire/AppTour`, `resources/js/app-tour.js` (15 KB) |

### 1.8 Settings

| Feature | Source |
| --- | --- |
| Perfil | `pages/settings/⚡profile` — ported |
| Segurança | `pages/settings/⚡security` (password ported), `⚡two-factor-setup-modal`, `⚡google-connection` |
| Integrações | `pages/settings/⚡google-calendar` |
| Plano | `pages/settings/⚡subscription`, `SubscriptionPlan` — ported |
| Service catalog | `pages/settings/⚡service-catalog` (515 lines), `service_catalog_items` |
| Appearance | `pages/settings/⚡appearance` |
| Delete account | `pages/settings/⚡delete-user-modal` |

### 1.9 Admin

| Feature | Source |
| --- | --- |
| User list | `Livewire/Admin/UserList` |
| Lead list + invites | `Livewire/Admin/LeadList`, `Actions/Leads/{InviteLead,SendInviteLink}` |
| WhatsApp invite | `Http/Controllers/Admin/InvitationWhatsAppController`, `Support/Invitations/*` |
| Network diagnostics | `Http/Controllers/Admin/NetworkDiagnosticsController` |
| Bug report attachments | `Http/Controllers/Reports/DownloadBugReportAttachmentController` |

### 1.10 Scheduled and console work

`PurgeStaleLeads`, `PurgeExpiredPatientRecords`, `BackfillAppointments`,
`BackfillLeadUsers`, `BackfillSignatureArchives`, `VerifySignatureArchives`,
`CheckLaunchReadiness`, `CheckSignatureConfiguration`, `SeedDefaultCatalogs`,
`GenerateSlugs`, `StampBetaTesters`, `MigrateFaceDrawingData`,
`AuditPatientCpf`.

---

## 2. Foundations

These unblock whole domains. A screen piece that depends on an unfinished
foundation is the one case where an agent should stop and port the foundation
first.

| # | Foundation | Unblocks | Status |
| --- | --- | --- | --- |
| F1 | `Patient` model + `patients`, `patient_contacts` tables, `for_user` scoping | all of §3.2 onward | `done` |
| F2 | Object storage (private R2/S3 disk, short-lived URLs) — `Services/StorageService` | photos, documents, archives | `done` — treatment-plan backgrounds, bug-report attachments and unsigned agreement PDFs get their upload function with their own pieces |
| F3 | `Procedure`, `ProcedurePhoto`, `ProcedureReturn` models + tables | §3.3, gallery, dashboard | `done` |
| F4 | HTML→PDF rendering (replaces dompdf) | prontuário, plan PDF, signed documents | built: headless Chromium over the DevTools pipe (`support::chromium`; `chromiumoxide` can't parse replies under the framework's `arbitrary_precision`). Wired to `PdfRenderer` for signed documents, prontuário, printing and plan PDFs; needs Chromium on the server (`CHROMIUM_PATH`). See [docs/spikes/F4-pdf-rendering.md](spikes/F4-pdf-rendering.md) |
| F5 | Signature core: `signature_events`, `pending_signatures`, content hash, archiver, QR, append-only guards | §3.4, public signing, verification | `done` |
| F6 | Google OAuth + Calendar client | sign-in, settings integrations, agenda sync | `done` |
| F7 | TOTP two-factor + recovery codes | settings Segurança | `done` |
| F8 | `ServiceCatalogItem` + default catalog seeding | procedure form, treatment plans | `done` — registration (8.4 and any sign-up path) must call `ServiceCatalogItem::seed_defaults_for` when it lands |
| F9 | `UserReturnInterval` + return projection | returns, dashboard opportunities | `done` |
| F10 | `Invitation` model + invite mail/WhatsApp link | admin, invite registration | `done` |
| F11 | Money (BRL) and CPF input masks as shared components | patient form, plans, prepaid contract | partly done (`support::identity`, `support::money`, `lib/masks.ts`: CPF, CEP, phone, BRL) |
| F12 | Admin role on `User` + policy | §3.9 | `done` (with 9.1) |

> **F4 was spiked.** The ported views render through headless Chromium. The
> decision record, the PDF inventory and the open risk (confirm Chromium on
> the Cloud plan first) are in
> [docs/spikes/F4-pdf-rendering.md](spikes/F4-pdf-rendering.md).

---

## 3. Port tree

Order within a domain matters; domains themselves can be worked in parallel
once their foundations land.

### 3.1 Settings (continues)

- **1.1 Segurança — password change** · `pages/settings/⚡security` · depends: none · `done`
- **1.2 Segurança — two-factor** · `⚡two-factor-setup-modal`, `two-factor/⚡recovery-codes` · depends: F7 · `done`
- **1.3 Segurança — Google account** · `⚡google-connection` · depends: F6 · `done`
- **1.4 Integrações — Google Calendar** · `⚡google-calendar` · depends: F6 · `done`
- **1.5 Plano** · `⚡subscription` · depends: none · `done`
- **1.6 Delete account** · `⚡delete-user-modal` · depends: F1 (cascades through patient data) · `done` (endpoint only)
- **1.7 Service catalog** · `⚡service-catalog` · depends: F8 · `done` (the return intervals on that page are 2.6)

### 3.2 Patients

- **2.1 Listing, search, filters** · `Patients/Index` + view · depends: F1 · `done`
  - **2.1.1 Data filters and row badges** — the Docs pendentes, Retorno em atraso, Com orçamento, Procedimento recente and Sem atividade recente tabs, plus the return, docs, last-procedure and budget badges · depends: 2.1, 3.1, 4.2, 7.4, F9 · `done`
- **2.2 New patient modal** · `Index::savePatient`, `x-patient-identity-fields`, `CepLookupService` · depends: 2.1, F11 · `done`
- **2.3 Row actions** — follow-up status, contact log, WhatsApp link · `RecordPatientContact`, `UpdatePatientFollowUp`, `WhatsAppLink` · depends: 2.1 · `done`
- **2.4 Show page shell** — header, identity, timeline · `Patients/Show` · depends: 2.1, F3 · `done`. Still to fill in as their pieces land: the action shelf links (procedure, photos, docs, budget, schedule), the missing-items checklist (agreements, anamnese, image authorization), upcoming appointments, treatment plans and each procedure's returns panel
  - **2.4.1 Edit patient** · `Show::openEdit/saveEdit` · depends: 2.4 · `done`
  - **2.4.2 Photo upload** · `Show::uploadPhotos` · depends: 2.4, F2, F3 · `done`
  - **2.4.3 Photo gallery + comparison** · `Show::openGallery/openComparison` · depends: 2.4.2 · `done`
  - **2.4.4 Delete procedure** · `Show::deleteProcedure` · depends: 2.4, F3 · `done`
  - **2.4.5 Follow-up panel** · `Show::saveFollowUp` · depends: 2.4, F9 · `done`
- **2.5 Contacts panel** — a panel on the patient page, not its own screen · `Patients/Contacts` · depends: 2.3, 2.4 · `done`
- **2.6 Return intervals** · `Actions/Patients/SaveReturnIntervals` · depends: F9 · `done`
- **2.7 Prontuário PDF** · `Patients/Prontuario` · depends: 2.4, F4 · `done`
- **2.8 Archive + erasure** — archiving lives on the patient page (`Show::archivePatient`), not the list rows · `ArchivePatient`, `PurgePatientRecords`, `patient_erasures` · depends: 2.3, 2.4 · `done`

### 3.3 Procedures

- **3.1 New procedure — steps 1–2** (service, category, date, value) · `Procedures/Create` · depends: F3, F8 · `done`
- **3.2 New procedure — photos step** · `Create::updatedNewPhotos` · depends: 3.1, F2 · `done`
- **3.3 New procedure — face marking** · `SaveProcedureMarking`, `face-marking-engine.js` · depends: 3.2 · **large, split again when started** · `done` (pad + save, legacy migration command, read-only marking on the procedure term)
- **3.4 New procedure — return step** · `Create::expectedReturnDate` · depends: 3.1, F9 · `done`
- **3.5 Edit procedure** · `Procedures/Edit` · depends: 3.1 · `done`
- **3.6 Returns list** · `Procedures/Returns` · depends: F9 · `done`
- **3.7 Before/after gallery** · `Gallery/BeforeAfter` · depends: 2.4.3 · `done`

### 3.4 Agreements and signatures

- **4.1 Signature core** · `Actions/Signatures/RecordSignatureEvent`, `Support/Signatures/*` · depends: F5 · `done`
- **4.2 Agreements hub** · `Agreements/Hub` · depends: 4.1, 2.4 · `done`
- **4.3 Image authorization** · `Agreements/ImageAuthorization` · depends: 4.2 · *smallest agreement — port it first as the pattern* · `done`
- **4.4 Anamnese** · `Agreements/Anamnese` · depends: 4.3 · `done`
- **4.5 Service contract** · `Agreements/ContratoServicos` · depends: 4.3 · `done`
- **4.6 Withdrawal / interruption** · `Agreements/DesistenciaInterrupcao` · depends: 4.3 · `done`
- **4.7 Prepaid contract** · `Agreements/ContratoPagamentoAntecipado` · depends: 4.3, F11 · **large** · `done`
- **4.8 Procedure agreement** · `Procedures/Agreement` · depends: 4.3, 3.1 · `done`
- **4.9 Signing links** · `IssueSigningLink`, `signing-link-share.js` · depends: 4.1 · `done`
- **4.10 Public signing page** · `Livewire/PublicSign` · depends: 4.9 · **large, split by step** · `done` (every document type)
- **4.11 Identity challenge** · `ConfirmSignerIdentity`, `DeclarePatientIdentity` · depends: 4.10 · `done`
- **4.12 Public verification** · `Signatures/VerifyController` · depends: 4.1 · `done`
- **4.13 Signed document download** · `DownloadSignedDocumentController` · depends: 4.1, F2 · `done`
- **4.14 Archive integrity command** · `VerifySignatureArchives` · depends: 4.1 · `done`

### 3.5 Agenda

- **5.1 Appointment model + tables** · `appointments`, `appointment_removals` · depends: F1 · `done`
- **5.2 Today / tomorrow lists** · `Scheduling/{TodayAgenda,TomorrowList}` · depends: 5.1 · `done`
- **5.3 Appointment form** · `Scheduling/AppointmentForm` · depends: 5.1 · `done`
- **5.4 Confirm, outcome, undo** · `Actions/Scheduling/{Confirm,RecordOutcome,Undo*}` · depends: 5.2 · `done`
- **5.5 WhatsApp confirmation link** · `Support/Messaging/WhatsAppLink` · depends: 5.2 · `done`
- **5.6 Calendar grid** · `Livewire/Agenda`, `Support/Scheduling/WeekTimeGrid` · depends: 5.1 · `done`
- **5.7 Drag to move** · `calendar-drag.js`, `MoveAppointment` · depends: 5.6 · `done`
- **5.8 Link procedure to appointment** · `LinkProcedureToAppointment` · depends: 5.1, 3.1 · `done`
- **5.9 Google Calendar connection** · `ConnectGoogleCalendar` · depends: F6, 1.4 · `done`
- **5.10 Export to Google** · `SyncAppointmentToGoogle`, `ExportAppointmentToGoogle` job · depends: 5.9 · `done`
- **5.11 Import from Google** · `ReconcileGoogleCalendarEvents`, `unlinked_google_slots` · depends: 5.9 · `done` (slots are stored; showing and linking them is 5.13)
- **5.12 Webhook + channel renewal** · `GoogleCalendarWebhookController`, `RenewGoogleCalendarChannels` · depends: 5.11 · `done`
- **5.13 Unlinked Google slots on the agenda** · `unlinked-slot-card`, `LinkUnlinkedGoogleSlot`, `LinkGoogleSlotForm` · depends: 5.11

### 3.6 Dashboard

- **6.1 Today panel** · `Livewire/Dashboard` · depends: 5.2 · `done`
- **6.2 Period navigation** · `Dashboard::show{Previous,Next,Current}Period` · depends: 6.1 · `done`
- **6.3 Opportunities** (overdue returns, pending docs) · depends: 6.1, F9, 4.2 · `done`
- **6.4 Day detail** · `Dashboard::openDayDetail` · depends: 6.1 · `done`

### 3.7 Documents and plans

- **7.1 Document centre** · `Documents/Index`, `ListPatientDocuments` · depends: 4.2 · `done`
- **7.2 Share links** · `AuthorizeShareLink` · depends: 7.1, 4.9 · `done`
- **7.3 Printing** · `Documents/PrintController` · depends: 7.1, F4 · `done`
- **7.4 Treatment plan list** · `TreatmentPlans/Index` · depends: F1, F8 · `done`
- **7.5 Create plan** · `TreatmentPlans/Create` · depends: 7.4, F11 · `done`
- **7.6 Edit plan** · `TreatmentPlans/Edit` · depends: 7.5 · `done`
- **7.7 Public plan view** · `TreatmentPlans/PublicView` · depends: 7.5 · `done`
- **7.8 Plan PDF** · `TreatmentPlans/PdfController` · depends: 7.5, F4 · `done`
- **7.9 Statistics** · `Statistics/Index` · depends: 3.1 · `done`

### 3.8 Account and onboarding

- **8.1 Password reset** · Fortify `forgot`/`reset` views · depends: none · `done`
- **8.2 Email verification** · `verify-email` · depends: none · `done`
- **8.3 Google sign-in** · `AuthenticateWithGoogle` · depends: F6 · `done`
- **8.4 Invite registration** · `Auth/InviteRegister` · depends: F10 · `done`
- **8.5 Guided tour** · `AppTour`, `app-tour.js` · depends: most screens — do late
- **8.6 Bug report** · `Reports/BugReportForm` · depends: F2 · `done`

### 3.9 Admin

- **9.1 Admin role + policy** · depends: F12 · `done`
- **9.2 User list** · `Admin/UserList` · depends: 9.1 · `done`
- **9.3 Lead list** · `Admin/LeadList` · depends: 9.1 · `done`
- **9.4 Invite a lead** · `InviteLead`, `SendInviteLink` · depends: 9.3, F10 · `done`
- **9.5 WhatsApp invite** · `InvitationWhatsAppController` · depends: 9.4 · `done`
- **9.6 Network diagnostics** · `Admin/NetworkDiagnosticsController` · depends: 9.1 · `done`

### 3.10 Maintenance

- **10.1 Purge stale leads** · `PurgeStaleLeads` · depends: none — leads are ported · `done`
- **10.2 Purge expired patient records** · `PurgeExpiredPatientRecords` · depends: 2.8 · `done`
- **10.3 SEO sitemap + robots** · `Seo/*` · depends: none · `done`
- **10.4 Launch readiness check** · `CheckLaunchReadiness` · depends: most of the above · `done`

---

## 4. Starting points that are not blocked

Anyone picking up work right now can take any of these without waiting:

| Piece | Why it's free |
| --- | --- |
| 5.13 Unlinked Google slots on the agenda | 5.11 stores the slots; start after the agenda edit-on-click PR, which touches the same files |
| 8.5 Guided tour | every screen it walks through is ported; do it after the agenda work above lands |
| Mail over SMTP | the PHP app sends through `MAIL_HOST`; laravel-rust has no SMTP transport, so the app needs its own. Last piece before cutover |
