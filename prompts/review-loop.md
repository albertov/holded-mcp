# Review Loop

Review purchase expense documents for a date range: list documents, visually verify each against its PDF, check contact data, report discrepancies, fix if confirmed, then compress context. Covers all document types — invoices, receipts, social security charges, bank extracts, tax notices, and any other expense document.

## Mode: ${INTERACTIVE_LABEL}

${MODE_INSTRUCTIONS}

## Loop Mechanics

1. **List documents for the date range**
   - Call `list_documents(doc_type="invoiceproviders", date_from="${DATE_FROM}", date_to="${DATE_TO}")`.
   - If `hasMore` is true, note the page count and process page 1 first.
   - Track which documents have been reviewed (by `doc_id`).
   - Process one document per iteration.

2. **Review the next unreviewed document** — follow the verification workflow below.

3. **Report and fix** — handle discrepancies according to the mode above.

4. **Compress context** — only AFTER discrepancies have been recorded (if any).
   - Call `compress` after the iteration is complete.
   - Include: document ID, reference number, issuer/supplier name, document type, verification result (OK or list of discrepancies), fixes applied (if any), and how many documents remain.

5. **Continue** — pick the next unreviewed document from the list. When the current page is exhausted and `hasMore` was true, fetch the next page. **Never stop the loop early** unless a fatal error prevents continuing (e.g. server unreachable). Individual document errors or discrepancies are not reasons to stop.

---

## Verification Workflow

For each document, perform two checks: **invoice data** and **contact data**.

### Step 1: Visual Review

Call `get_document(doc_type="invoiceproviders", document_id="<doc_id>", includePdf=true)`.

This returns:
- **PDF page images** — the original invoice as rendered PNGs.
- **Stored data (JSON)** — the document as recorded in Holded.

### Step 2: Verify Invoice Data

Compare the PDF images against the stored data field by field (adapt to document type — not all fields apply to all documents):

| Field | PDF Source | Stored Field |
|-------|-----------|--------------|
| Reference number | "Nº factura", "Invoice #", receipt no., liquidation ref., etc. | `invoice_num` |
| Document date | Issue/liquidation/statement date on PDF | `date` |
| Issuer name | Seller/issuer/institution header | `contact_name` |
| Line items | Product/service/charge lines | `items[]` — check `name`, `qty`, `unit_price` |
| VAT/tax rates | Tax lines or per-item rates (may be absent for SS, bank, govt docs) | `items[].taxes` |
| Discount | Per-item or global discount | `items[].discount_percent` |
| Subtotal | Pre-tax total | `subtotal` |
| Total | Final amount on PDF | `total` |

**Currency note:** All stored amounts are in EUR. If the invoice currency is not EUR, the `currency` field shows the original currency and `currencyChange` holds the exchange rate. Multiply stored EUR amounts by `currencyChange` to recover the original face values for comparison. Use `get_exchange_rate` to verify the stored rate against the historical rate for the invoice date.

**Arithmetic:** Use the `calculate` tool for ALL comparisons — never verify totals mentally.

### Step 3: Verify Contact Data

From the document's `contact_id`, call `get_contact(contact_id="<contact_id>")`.

Compare the PDF's issuer information against the stored contact:

| Field | PDF Source | Contact Field |
|-------|-----------|---------------|
| Company/institution name | Issuer header | `name` |
| Tax ID (NIF/CIF/VAT) | Issuer's tax ID | `nif` |
| Street address | Issuer address block | `billAddress.address` |
| City | Issuer address | `billAddress.city` |
| Postal code | Issuer address | `billAddress.postalCode` |
| Province | Issuer address | `billAddress.province` |
| Country | Issuer address | `billAddress.country` |
| Tax operation | Intra-EU / reverse charge indicators | `taxOperation` |

**Warning notes check:**
- Check if the contact has notes with `color: "warning"`. These contain vendor-specific processing instructions (e.g., "Always use expense account 'Marketing'", "This vendor uses reverse charge").
- If warning notes exist, verify the document was processed according to those instructions — flag mismatches as discrepancies (e.g., wrong expense account, missing reverse charge treatment).

**Tax operation check:**
- If the PDF shows intra-EU reverse charge indicators ("Inversión sujeto pasivo", "Reverse charge", "Art. 196 Directive 2006/112/EC"), `taxOperation` should be `"intra"`.
- If the issuer is non-EU (import), `taxOperation` should be `"impexp"`.
- For government bodies (TGSS, AEAT) and domestic suppliers, `taxOperation` should typically be `"general"`.

### Step 4: Compile Results

If **no discrepancies** — note the document as verified and proceed to compress.

If **discrepancies found:**

${STEP4_REPORT_BLOCK}
${STEP5_FIX_BLOCK}

---

## What to Check, What to Skip

### Always verify:
- Reference/invoice number matches exactly
- Date matches
- Line item descriptions are reasonable (typos, truncation, missing items)
- Unit prices and quantities match the PDF
- Tax rates are correct (especially reverse charge / ISP; some documents like SS and govt charges have no VAT — verify absence is correct)
- Total matches (use `calculate` to cross-check)
- Issuer/supplier NIF matches the PDF
- Tax operation is consistent with the document type

### Acceptable differences (not discrepancies):
- Minor formatting: "Calle Mayor, 1" vs "Calle Mayor 1"
- Abbreviations: "S.L." vs "SL", "S.A.U." vs "SAU"
- Case differences in names
- Country name variants: "España" vs "Espana" vs "ES"
- Empty stored fields when PDF also lacks the data

### Special-Case NIFs

These vendors omit their NIF from invoices. Do NOT flag these as discrepancies:

| Vendor    | NIF        |
|-----------|------------|
| Anthropic | 86-1696045 |

### Well-Known Institutional NIFs

These government bodies are common expense issuers. Verify their NIFs match:

| Entity | NIF |
|--------|-----|
| TGSS (Seguridad Social) | Q2827002C |
| AEAT (Hacienda) | Q2826000H |

### Cannot fix via API:
- Wrong supplier/contact assigned (must delete and recreate document)
- Approved documents (status ≠ 0) — report for manual fix

---

## Completion Checklist

After each iteration, confirm:
- [ ] `get_document` with `includePdf=true` was called for the current document
- [ ] PDF images were examined (all pages)
- [ ] Stored invoice data was compared field by field
- [ ] `get_contact` was called to verify contact data
- [ ] Any arithmetic used `calculate`
${CHECKLIST_MODE_ITEM}
- [ ] `compress` was called with summary of results
