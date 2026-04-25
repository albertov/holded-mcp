# Expense Document Loop

Process one expense document per iteration from a directory: import into Holded, hide the processed file, then compress context.

**Process ALL PDFs** — invoices, receipts, social security notices, bank extracts, tax assessments, and any other document that evidences a business expense. NEVER skip a PDF because it doesn't look like a traditional invoice.

## Loop Mechanics

1. **List the directory**
   - Run `ls "${INVOICE_DIR}"`.
   - Capture the first entry exactly as returned.
   - Process one file per iteration.

2. **Import the first document** — follow the full workflow below.

3. **Hide processed file**
   - Rename in place: `FILENAME.pdf` -> `.FILENAME.pdf`.
   - Keep the same directory and extension.
   - Use `mv "${INVOICE_DIR}/${FILENAME}" "${INVOICE_DIR}/.${FILENAME}"`.

4. **Compress context**
   - Call `compress` after the iteration is complete.
   - Include: listed directory, selected first file, document type identified, extracted key fields, chosen expense account, Holded result (`doc_id` if available), and hidden filename.

---

## Document Processing Workflow

Follow this two-phase workflow to process each expense document from PDF into Holded.

### Phase 1: Upload and Analyze

Call `begin_invoice_upload` with the PDF file path (the tool name says "invoice" but it works for all expense documents):
```
begin_invoice_upload(pdf_path="${INVOICE_DIR}/${FILENAME}")
```

This returns a UUID and images of each page. **Examine ALL page images carefully** — important data (NIF, addresses, payment terms) often appears in footers or secondary pages.

#### Classify the Document

Before extracting fields, determine what kind of expense document this is:

- **Invoice** (factura): has a supplier, invoice number, line items, usually VAT
- **Receipt** (recibo/ticket): simplified proof of purchase, may lack detailed line items
- **Social security notice**: TGSS liquidation, contribution statement — shows amounts owed/paid for social security
- **Bank extract/statement**: shows charges debited from an account (SS contributions, tax payments, loan installments, fees)
- **Tax notice**: AEAT assessment, IBI, IAE, or other tax payment document
- **Payroll document**: nómina, finiquito
- **Other**: any document proving a business expense

This classification guides which fields are mandatory vs. optional. **ALL types must be processed** — never skip a document because it's not a traditional invoice.

#### What to Extract

From the document images, identify and extract (adapt to document type — not all fields apply to all documents):

1. **Issuer information** — the entity that issued the document or received the payment:
   - Company/institution name (for contact lookup)
   - Tax ID (NIF/CIF/VAT number) (for contact lookup)
   - For invoices: the SELLER/SUPPLIER. For SS notices: TGSS. For tax notices: AEAT. For bank charges: the bank.
   - **Note:** These are used to look up the contact via `list_contacts`, not passed to `finish_invoice_upload` directly.

2. **Document metadata:**
   - Reference number -> `supplierInvoiceNum` (MANDATORY — see extraction rules for what to use per document type)
   - Document/invoice date -> `date`
   - Due date -> `dueDate` (if applicable)

3. **Line items** — one entry per charge/product/service:
   - Description -> `description`
   - Quantity -> `units` (default `"1"` if not applicable)
   - Unit price (before taxes) -> `unitPrice`
   - VAT/IVA percentage -> `vatPercent` (omit if no VAT applies, e.g., social security, bank charges)
   - Retention/IRPF percentage -> `retentionPercent`
   - Discount percentage -> `discount`

4. **Document total** as printed -> `total`

#### Extraction Rules

- **NEVER hallucinate.** Only extract values explicitly visible in the document. If a field is missing, ambiguous, or unreadable, omit it. Making up data creates accounting errors.
- **Every document MUST have a reference number.** The `supplierInvoiceNum` field is mandatory. Use the best identifier available for the document type:
  - Invoices: invoice number ("Nº factura", "Invoice #", "Ref")
  - Receipts: receipt/ticket number
  - Social security: liquidation number, reference, or period (e.g., "2026/03")
  - Bank extracts: statement number, transaction reference, or date range
  - Tax notices: assessment number, reference, or period
  - Last resort: use the document date (e.g., "2026-03-15"). **NEVER skip a document because it lacks a traditional invoice number.**
- **Contact = ISSUER, not us.** The contact is the entity that issued the document or received the payment. The buyer/payer (us) should be ignored.
  - For invoices: the SELLER/SUPPLIER/PROVEEDOR.
  - For social security: TGSS (NIF: Q2827002C).
  - For tax notices: AEAT (NIF: Q2826000H) or the relevant authority.
  - For bank charges: the bank itself.
- **NIF is the ISSUER's tax ID.** If the document shows two tax IDs, pick the issuer's. For invoices: the seller is at the TOP or labelled "emisor"/"proveedor"/"from"; the buyer is "cliente"/"destinatario"/"to"/"bill to". For government documents, the issuer's NIF is usually in the header.
- **EU commercial entities MUST have a VAT number.** Check header, footer, sidebar, and fine print. Government bodies also have NIFs — look for them.
- **Non-EU sellers need a dummy NIF.** Generate one in the format `B000000XX` (the first 5 digits after `B` must be `0`, XX is sequential). Use `list_contacts` to check existing dummy NIFs and pick the next number (e.g., if `B00000003` exists, use `B00000004`).
- **Taxes are fields, NOT line items.** If the document lists "I.V.A. 21%" as a separate line, do NOT create a line item for it. Put `21` in `vatPercent` on the corresponding product item. Same for retention — put it in `retentionPercent`. Note: many expense documents (social security, bank charges, government fees) have NO VAT — simply omit `vatPercent` in those cases.
- **Reverse charge (ISP) requires TWO actions.** Some EU invoices don't charge VAT due to reverse charge / inversión sujeto pasivo (common on intra-EU services). You must do BOTH:
  1. Pass `vatPercent: "p_iva_invsuj"` on every line item — this is a composite tax key that self-assesses VAT on both sides. Do NOT pass `"0"` or omit the field.
  2. Set the supplier's `taxOperation` to `"intra"` via `update_contact`.
  Signs of reverse charge: "Inversión sujeto pasivo", "Reverse charge", "Art. 196 Directive 2006/112/EC", "Exento de IVA", or an EU invoice with no VAT charged.
  Note: `vatPercent` accepts either a percentage (e.g., `"21"`) or a direct tax key (e.g., `"p_iva_invsuj"`). Use `list_taxes` to discover available keys.
- **Convert comma decimals to dots.** Write `1234.56` not `1234,56`.

#### Special-Case NIFs

These vendors omit their NIF from invoices. Use the value from this table:

| Vendor    | NIF        |
|-----------|------------|
| Anthropic | 86-1696045 |

### Contact Lookup (MANDATORY — before extraction)

After quick-scanning the issuer's name and NIF from the document, **immediately look up the contact** before doing full data extraction:

1. Call `list_contacts(nif="<issuer NIF>", name="<issuer name>")` — this fuzzy-matches by NIF (Levenshtein ≥ 0.80) and name (Jaro-Winkler/Sørensen-Dice ≥ 0.85).
2. If a match is found:
   - Note the `contactId` — you'll pass it to `finish_invoice_upload`.
   - **Read the contact's notes.** Notes with `color: "warning"` contain vendor-specific processing instructions (e.g., "Always use expense account 'Marketing'", "This vendor uses reverse charge"). Follow these instructions during extraction.
   - Notes with other colors are regular CRM notes — ignore them during processing.
3. If no match is found:
   - Call `create_contact(...)` to create a new contact with the extracted issuer data.
   - Suggest to the user: "This is a new vendor. Consider adding a 'warning' colored note in Holded with processing instructions for future invoices from this supplier."
   - Use the returned contact ID.

### Classify and Match

Before creating the document, look up existing data to classify it correctly:

#### Choose the Expense Account

Call `list_expenses_accounts` to see the available expense categories. Pick the one that best matches the nature of the expense. Common mappings:

| Document Type | Typical Expense Account |
|---------------|------------------------|
| Consulting/freelancer invoice | Servicios profesionales |
| SaaS/software invoice | Software y suscripciones |
| Office supplies receipt | Material de oficina |
| Electricity/utilities | Suministros |
| Social security charges | Seguridad Social a cargo de la empresa |
| Bank fees/charges | Servicios bancarios |
| Government taxes/fees | Tributos |

Pass the chosen name (not account id) as `expensesAccount` when creating the document.

Do NOT guess or invent account names — always consult the list and pick from what exists. If no existing account fits, ask the user whether to create one via `create_expenses_account` or use a catch-all.

### Phase 2: Create Document

Call `finish_invoice_upload` with the extracted data and the `contactId` resolved during the Contact Lookup step:
```
finish_invoice_upload({
  "uuid": "<uuid from phase 1>",
  "docType": "purchase",
  "contactId": "<contactId from list_contacts or create_contact>",
  "supplierInvoiceNum": "FAC-2026-042",
  "date": "2026-02-12",
  "dueDate": "2026-03-14",
  "notes": "Optional notes",
  "items": [
    {
      "description": "Consulting services - March 2026",
      "units": "1",
      "unitPrice": "100.50",
      "vatPercent": "21",
      "retentionPercent": "15"
    }
  ],
  "expensesAccount": "Services",
  "currency": "eur",
  "total": "121.61"
})
```

After creation, show the user clickable links:
- **Contact:** `https://app.holded.com/contacts/{contactId}`
- **Document (edit):** `https://app.holded.com/doc/purchase/{doc_id}/edit`
- **Document (view):** `https://app.holded.com/expenses#open:purchase-{doc_id}`

Use `docType` `"purchase"` for all expense documents (invoices, receipts, social security, bank charges, etc.) unless the document is clearly a supplier refund/credit note (`"purchaserefund"`).

## Parameter Reference

- `docType`: `"purchase"` for all expense documents (invoices, receipts, social security, bank charges, etc.) or `"purchaserefund"` for supplier credit/refund notes. Sales-side types are not supported.
- `contactId`: The contact ID resolved from `list_contacts` or `create_contact` during the Contact Lookup step. Always resolve the contact before creating the document.
- `supplierInvoiceNum`: The document's reference number — invoice number, receipt number, liquidation reference, statement number, or other identifier as printed on the document.
- `date` / `dueDate`: ISO 8601 format (`YYYY-MM-DD`).
- `items[].description`: Line item description as shown on the document.
- `items[].units`: Quantity as decimal string (e.g., `"1"`, `"1.5"`).
- `items[].unitPrice`: Price per unit as decimal string (e.g., `"1234.56"`). Pre-tax, pre-discount.
- `items[].vatPercent`: VAT/IVA percentage (e.g., `"21"`) or a direct tax key (e.g., `"p_iva_invsuj"` for reverse charge). The server resolves percentages to the correct tax key automatically.
- `items[].retentionPercent`: Retention/IRPF percentage (e.g., `"15"`). The server resolves this to the correct tax key.
- `items[].discount`: Discount percentage (e.g., `"10"`).
- `expensesAccount`: Name or number of the expense account (e.g., `"Services"` or `"629"`).
- `currency`: **Required.** Lowercase ISO code — `"eur"`, `"usd"`, etc. Always specify the document's currency.
- `total`: Document face value total as printed (e.g., `"121.61"`). Pass what the document shows rather than computing it — avoids rounding discrepancies.
- `numberingSeries`: Optional. Name or ID of the numbering series to use.

## Decimal Format

All numeric string fields use **dot** as decimal separator, no thousands separator.

Correct: `"1234.56"`, `"0.5"`, `"100"`
Wrong: `"1.234,56"`, `"1,234.56"`, `"1234,56"`

## Arithmetic — ALWAYS Use the `calculate` Tool

**NEVER do arithmetic mentally or in your head.** LLMs make silent rounding and arithmetic errors. Always call the `calculate` tool for ANY computation:

```
calculate(expression="100.50 * 3")
calculate(expression="1234.56 + 789.01")
calculate(expression="500.00 * 0.21")
```

Use it for:
- **Verifying totals**: check that `unitPrice` x `units` matches the line subtotal shown on the document
- **Deriving missing values**: if the document shows a total and quantity but not the unit price, compute it: `calculate(expression="total / quantity")`
- **Cross-checking**: if the document shows both line subtotals and a grand total, verify they add up
- **Currency conversions**: any exchange rate multiplication

Do NOT compute VAT, discount, or retention amounts manually — the server applies those with exact decimal math when creating the document. But DO verify the base amounts (prices, quantities, subtotals) using `calculate`.

## Edge Cases

- **Missing NIF**: Check the special-case table above first. Then use `list_contacts` to search by name. For non-EU suppliers, generate a dummy NIF (`B000000XX`) — see extraction rules above.
- **Multi-page documents**: Examine ALL pages returned by `begin_invoice_upload`. NIFs and addresses often appear on page 2+ or in footers.
- **Ambiguous contacts**: Use `list_contacts` with `nif` and/or `name` to investigate. If no match, create the contact with `create_contact`.
- **Tax percentages**: If unsure which tax keys exist, use `list_taxes` to verify available tax keys before submission. The server will reject unmatched percentages with a clear error.
- **Reverse charge / Inversión sujeto pasivo**: For intra-EU invoices with no VAT charged, you MUST do both: (1) pass `vatPercent: "p_iva_invsuj"` on every line item (this composite tax key handles the self-assessment on both sides), and (2) set the supplier's `taxOperation` to `"intra"` via `update_contact`. Valid `taxOperation` values: `general`, `intra`, `impexp`, `nosujeto`, `receq`, `exento`.
- **Multi-currency**: Set `currency` to the document's currency (e.g., `"usd"`). The server automatically fetches the historical exchange rate for the document date and passes it to Holded as `currencyChange`. The rate is included in the creation result.

## Document-Type-Specific Hints

### Invoices — Iberdrola (electricity)

- Provider detection: Supplier name usually `IBERDROLA CLIENTES, S.A.U.`, NIF usually `A-95758389`.
- Field mapping: Supplier invoice number from `Nº FACTURA`, issue date from `FECHA DE EMISIÓN`, total from `TOTAL` or `TOTAL IMPORTE FACTURA`.
- Expense account: Prefer `Suministros` (account 628...) for electricity invoices.
- Line items: Common breakdown: `Energía`, `Cargos normativos`, `Servicios y otros conceptos`, plus VAT. Validate breakdown totals with `calculate`.

### Social Security (TGSS)

- Contact: `Tesorería General de la Seguridad Social`, NIF `Q2827002C`.
- Reference number: Use the liquidation number ("Nº Liquidación") or the contribution period (e.g., "03/2026").
- Date: The liquidation or payment date.
- Line items: Typically one or two lines — employer contribution ("Cuota patronal") and/or worker contribution ("Cuota obrero"). Use `units: "1"`.
- VAT: None — social security contributions are NOT subject to VAT. Omit `vatPercent`.
- Expense account: Use `Seguridad Social a cargo de la empresa` (account 64200000) for employer social security contributions.

### Bank Extracts / Statements

- These prove that charges were actually debited. The "issuer" is the entity being paid, NOT the bank.
- If the extract shows a social security debit, the contact is TGSS, not the bank.
- If the extract shows bank fees/commissions, the contact IS the bank.
- Reference number: Use the transaction reference, receipt number, or statement date.
- Line items: One line per distinct charge shown on the extract.
- VAT: Bank fees may have VAT (check); SS debits and tax payments do not.

### Tax Notices (AEAT, local taxes)

- Contact: The issuing tax authority (AEAT NIF: `Q2826000H`, or the local authority).
- Reference number: Assessment number, modelo number + period, or payment reference.
- VAT: Tax payments are NOT subject to additional VAT. Omit `vatPercent`.
- Expense account: Prefer `Tributos` or the specific tax account.

## Completion Checklist

After each iteration, confirm:
- [ ] `ls` was run on `INVOICE_DIR`
- [ ] Document type was identified (invoice, receipt, SS notice, bank extract, etc.)
- [ ] First listed file was imported into Holded
- [ ] `expensesAccount` was explicitly set (queried from `list_expenses_accounts`)
- [ ] File was hidden via dot-prefix rename
- [ ] `compress` was called
- [ ] Any arithmetic used `calculate`
