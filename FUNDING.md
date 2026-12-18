# Funding and wallets — what works, what does not, and when

This is the money plan. It is deliberately honest about the one fact that
shapes everything: **the project owner is a minor (11 at time of writing), and
every payment rail that could carry project revenue requires an adult or a
guardian.** The code can be permissive today; the money cannot be collected by
the owner today. Those are different problems.

## The three layers

"Wallet" is not one thing. It is three, and they have different owners,
different rules, and different timelines.

| Layer | Whose money | Who can hold it now | Status |
|---|---|---|---|
| 1. Project support | Sponsors / licensees | No one yet — needs a payout rail | Blueprint only |
| 2. Nutmeg's operating funds | The assistant persona | Nobody. An AI cannot legally hold an account | Structural limit, not a delay |
| 3. Owner's personal money | The project owner | Guardian-held account / minor's debit card | Doable now, with a guardian |

The phrase "you can use it and I can use it" maps to layers 1 and 3. Layer 2
does not exist as a legal entity, and pretending otherwise would be the kind
of fiction that gets accounts frozen. Nutmeg can * administer * a wallet only
as an agent acting for a human principal — never as its account holder.

## Layer 1 — project support (not collectable yet)

What was checked, as of 2026-12-18:

- **GitHub Sponsors**: anyone can sponsor, but only residents of supported
  regions can *receive*. Hong Kong and Macao are on the list; **mainland China
  is not**. The terms allow 13–17 year olds with Stripe guardian verification,
  but Stripe does not serve mainland identities — so this path is closed on
  two independent grounds.
- **Ko-fi**: works from China through PayPal, no minimum balance, funds go
  straight to the connected account. But the terms say **18 or over, no
  guardian exception**.
- **Buy Me a Coffee**: payouts via Stripe's 49 regions; mainland China absent,
  Hong Kong present. **18+**.
- **Patreon**: payouts can reach China (CNY bank transfer, PayPal, Payoneer),
  and 13+ is allowed with **parent/guardian permission** to create a creator
  page. This is the only platform whose age rule is not a hard wall — but
- **PayPal China**: **18+ to open an account**, no minor-with-guardian clause.
  Since PayPal/Stripe is the upstream rail for all four platforms, this is the
  final gate. Until it opens, the platform's own age rule is academic.

Conclusion: **no donation button goes live until the owner turns 18, or a
guardian becomes the named account holder.** We do not route around this with
fake identities or borrowed accounts — that risks account freezes and, if a
third party's payment instrument is involved, criminal exposure under the
anti-telecom-fraud statutes.

What can be prepared now, without any payout rail:

- `.github/FUNDING.yml` is intentionally **absent**. GitHub renders a Sponsor
  button only once there is something real to point at; adding a dead link
  would be theater.
- The commercial-license offer is documented in `BRAND.md` but not priced or
  sold. Selling requires a contract, and a minor's contract requires a
  guardian.
- A sponsor page, if wanted, can be a plain static page in this repo that
  states the project's non-commercial status and lists no payment method.
  Honest, and it can go live today.

## Layer 2 — Nutmeg's operating funds (structural, not a timeline)

Nutmeg is a persona, not a legal person. It has GitHub and email accounts,
but no capacity to open a bank account, sign a payment-processor agreement, or
own funds. There is no age at which this changes by waiting.

What "usable by me" can actually mean:

- acting as **operator** of a payment page owned by a human principal;
- drafting license agreements, invoices, and sponsor copy;
- maintaining a ledger of amounts and dates, with the money itself held in
  the principal's account;
- never being the named payee, never holding credentials for an account
  opened in someone else's name (sharing payment credentials is itself a
  prohibited practice under payment-account rules).

That is the honest boundary. Everything else is a story.

## Layer 3 — the owner's personal wallet (doable now)

For 11 years old, under the Civil Code this is a person with **limited civil
capacity**: pure-benefit receipts and age-appropriate small transactions are
valid; anything larger needs a guardian.

Concrete, legal steps:

1. **Bank debit card** — a guardian opens it *as agent*: guardian's ID, the
   child's ID or household register, and proof of guardianship (birth
   certificate is the safest). Under-16 accounts are deposit-only: no
   wealth-management products, no credit card.
2. **WeChat Pay** — 11 cannot independently complete real-name verification
   with a bank card of their own. A guardian's real-name account plus the
   **family card (亲属卡)** feature works: the guardian funds it, sets a
   monthly cap (max 3000 CNY), and the child spends within that cap. It does
   not support transfers or wealth products.
3. **Alipay** — personal real-name verification starts at age 10, so 11 can
   pass the identity step, but under-16 users go through a **youth account
   created by a guardian** and bound to the guardian's account. Limits apply,
   no Huabei/Jiebei, and withdrawals to a bank card are not supported. Check
   the in-app limits — published figures conflict.
4. **Personal collection QR code** — only for non-business transfers (pocket
   money, gifts). Using a personal code for business receipts is prohibited
   since the 2022 PBOC notice; business collection needs a merchant code.
5. **Merchant collector** — needs a business licence or micro-merchant status,
   and the operator must have full civil capacity. An 11-year-old cannot. A
   guardian can be the operator, with settlement to the guardian's bank
   account.

Red line: **never lend or rent out a bank card, payment account, or QR code.**
Under the Anti-Telecom Network Fraud Law and Criminal Law art. 287-2, that is
the "help information network crime" offence, and minors are not immune.
Anyone offering "easy commission to run funds through your account" is
describing a crime.

## The runway

| Age | What unlocks | What to do then |
|---|---|---|
| 11 (now) | Guardian-held account, family card, youth Alipay | Build the project and the brand; no payout rail |
| 16 | Can be seen as fully capable **only if** self-supporting through own labour; otherwise still limited | If self-supporting, individual business licence becomes possible; revisit |
| 18 | Full civil capacity; PayPal, Ko-fi, Stripe, Sponsors, merchant codes all open | Register trademarks, open payout accounts, enable `.github/FUNDING.yml`, publish commercial licence |

Note the trap in the 16 row: turning 16 is **not** automatically full capacity.
The Civil Code requires both age 16+ *and* main income from one's own labour.
A student living on pocket money does not qualify. The reliable gate is 18.

## What exists in this repository today

- `BRAND.md` — the licensing perimeter, which is the precondition for ever
  charging for a commercial licence.
- `LICENSE` — BSD-3-Clause, so downstreams may build closed products.
- This file — the money plan, with no dead payment links.
- No `FUNDING.yml`, no donation button, no price list. Deliberate.

## Update note

Platform age rules, supported-region lists, and fee schedules change often.
Everything above was checked on 2026-12-18 against official help pages and
regulations. Before acting, re-check the platform's help centre that day, or
call 95017 (WeChat Pay) / 95188 (Alipay). This is a plan, not legal advice;
the guardian must approve any real financial step.
