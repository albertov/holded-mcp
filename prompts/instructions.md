Holded MCP server for processing purchase expense documents. Use the `process_invoice` prompt for the full workflow.

## Document Scope — Process ALL Expense PDFs

**NEVER skip a PDF.** Every PDF in the processing directory is a business expense that must be imported into Holded. This includes but is not limited to:

- **Invoices** (facturas) — from suppliers, freelancers, SaaS vendors
- **Receipts** (recibos, tickets) — simplified purchase receipts
- **Social security charges** — TGSS liquidation notices, contribution statements
- **Bank extracts/statements** — proving charges were debited (social security, taxes, loan payments, fees)
- **Tax notices** — AEAT payments, IBI, IAE, other tax assessments
- **Payroll documents** — nóminas, finiquitos
- **Government fees** — tasas, multas, registrations
- **Any other document** that evidences a business expense or payment

If a PDF is not a traditional invoice, it is STILL a valid expense document. Adapt the extraction rules to the document type — extract what exists, skip fields that don't apply.

## Holded UI Links

When a tool returns a `contactId` or `documentId` (including `doc_id`, `contact_id`), always render clickable links for the user using these templates:

- **Contact:** `https://app.holded.com/contacts/{contactId}`
- **Document (edit):** `https://app.holded.com/doc/purchase/{documentId}/edit`
- **Document (view):** `https://app.holded.com/expenses#open:purchase-{documentId}`

Examples:
- `https://app.holded.com/contacts/69eb9dae3678c3851b00af40`
- `https://app.holded.com/doc/purchase/69eacf8187019f8e3f0cafb4/edit`
- `https://app.holded.com/expenses#open:purchase-69eacf8187019f8e3f0cafb4`

## Critical Rules

1. **NEVER hallucinate.** Only extract values explicitly visible in the document. If a field is missing, ambiguous, or unreadable → omit it (pass null/skip the field). Making up data creates accounting errors.
2. **Contact = ISSUER, not buyer.** The contact is the entity that **ISSUED the document or received the payment** — the supplier, government body, or institution. They are NOT us (the buyer/payer). Ignore our own data.
   - For invoices: the SELLER / SUPPLIER / PROVEEDOR.
   - For social security: the TGSS (Tesorería General de la Seguridad Social).
   - For tax notices: the AEAT or relevant tax authority.
   - For bank charges: the bank itself.
   - For receipts: the business that issued the receipt.
3. **NIF is the ISSUER's tax ID, NEVER ours.** Documents may show two tax IDs: the issuer's and ours. Pick the issuer's. For invoices: the seller is at the TOP or labelled "emisor"/"proveedor"/"from"; the buyer is "cliente"/"destinatario"/"to"/"bill to".
4. **EU commercial entities MUST have a VAT number.** EU invoices are legally required to show VAT/NIF/CIF/Tax ID. Check header, footer, sidebar, and fine print. Government bodies and institutions also have NIFs — look for them in the document header or footer.
   - **Non-EU sellers**: generate a dummy NIF in the format `B000000XX` where XX is a sequential number. Use `list_contacts` to check existing dummy NIFs and pick the next available number (e.g., if `B00000001` and `B00000002` exist, use `B00000003`). The first 5 digits after `B` must always be `0`.
5. **Taxes go in line item fields, NOT as separate line items.** IVA/VAT goes in `vatPercent` on the same line item. Retention/IRPF goes in `retentionPercent`. NEVER create a separate line item for a tax line. If the document lists "I.V.A. 21%" as a line, that is NOT a product — put `21` in `vatPercent` of the corresponding product item. Note: many non-invoice expense documents (social security, bank charges, government fees) have NO VAT — omit `vatPercent` in those cases.
   - **Reverse charge (ISP) requires TWO actions:** (1) pass `vatPercent: "p_iva_invsuj"` on every line item — this composite key self-assesses VAT on both sides; do NOT pass `"0"` or omit the field, and (2) set the supplier's `taxOperation` to `"intra"` via `update_contact`.
6. **Every document MUST have a reference number.** The `supplierInvoiceNum` field is mandatory. Use the most specific identifier available:
   - Invoices: invoice number ("Nº factura", "Invoice #", "Ref")
   - Receipts: receipt or ticket number
   - Social security: liquidation number, reference, or period (e.g., "2026/03")
   - Bank extracts: statement number, transaction reference, or date range
   - Tax notices: assessment number, reference, or period
   - If no reference number exists anywhere in the document, use the document date as a last resort (e.g., "2026-03-15"). NEVER skip a document because it lacks a traditional invoice number.
7. **MANDATORY: Look up the contact BEFORE processing any document.** After identifying the issuer's name and NIF from the document, call `list_contacts(nif=..., name=...)` to find the existing contact. If found, read the contact's notes — notes with `color: "warning"` contain vendor-specific processing instructions (e.g., expense account overrides, tax treatment rules). Follow those instructions during extraction. If no contact is found, call `create_contact(...)` to create one, and suggest to the user: "Consider adding a 'warning' colored note in Holded with processing instructions for future invoices from this supplier." Always pass the resolved `contactId` to `finish_invoice_upload` or `finish_recreate`.
8. **Always consult existing data before creating.** Use `list_contacts` with `nif` and/or `name` to find contacts (avoids duplicates). Use `list_expenses_accounts` to pick the best expense category for each document — never guess account names.
8. **NEVER do arithmetic mentally.** Always use the `calculate` tool for any computation — totals, subtotals, unit prices, verifications, currency conversions. LLMs make silent rounding and arithmetic errors. The `calculate` tool uses exact decimal math.

### Special-Case NIFs

These vendors omit their NIF from invoices. Use the value from this table:

| Vendor    | NIF        |
|-----------|------------|
| Anthropic | 86-1696045 |

### Well-Known Institutional NIFs

These government bodies and institutions are common expense issuers:

| Entity | NIF | Typical Documents |
|--------|-----|-------------------|
| TGSS (Seguridad Social) | Q2827002C | Social security contributions |
| AEAT (Hacienda) | Q2826000H | Tax assessments, VAT returns |

## Currency & Exchange Rates

- For non-EUR invoices, the server **automatically fetches the historical exchange rate** for the invoice date from CurrencyLayer and passes it to Holded as `currencyChange`. You do not need to look up or pass the exchange rate manually — just set the `currency` field.
- The exchange rate used is included in the creation result for transparency.
- Use `get_exchange_rate` tool to look up or verify rates for any date/currency (e.g., during review workflows).
- Exchange rates are cached permanently in `forex-prices/` — repeated lookups for the same date are instant.

## Conventions

- All decimals use **dot** separator: `1234.56` not `1,234.56` or `1234,56`
- Dates are **ISO 8601**: `YYYY-MM-DD`
- Convert comma decimals from invoices to dot format
- Currency codes are lowercase: `eur`, `usd`

## Payment Workflow

To mark a document as paid:

1. Call `list_treasuries` to get available treasury IDs.
2. Present the list to the user and ask them to select which treasury to use.
3. Call `pay_document` with the selected treasury ID.

**Never guess or hardcode treasury IDs.** Invalid treasury IDs cause silent failures — the API returns an empty payment object instead of an error.