# Review Loop

Review purchase invoices for a date range: list documents, visually verify each against its PDF, check contact data, report discrepancies, fix if confirmed, then compress context.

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

4. **Compress context**
   - Call `compress` after the iteration is complete.
   - Include: document ID, invoice number, supplier name, verification result (OK or list of discrepancies), fixes applied (if any), and how many documents remain.

5. **Continue** — pick the next unreviewed document from the list. When the current page is exhausted and `hasMore` was true, fetch the next page.

---

## Verification Workflow

For each document, perform two checks: **invoice data** and **contact data**.

### Step 1: Visual Review

Call `review_document(doc_type="invoiceproviders", document_id="<doc_id>")`.

This returns:
- **PDF page images** — the original invoice as rendered PNGs.
- **Stored data (JSON)** — the document as recorded in Holded.

### Step 2: Verify Invoice Data

Compare the PDF images against the stored data field by field:

| Field | PDF Source | Stored Field |
|-------|-----------|--------------|
| Invoice number | "No factura", "Invoice #", etc. | `invoice_num` |
| Invoice date | Issue date on PDF | `date` |
| Supplier name | Seller/issuer header | `contact_name` |
| Line items | Product/service lines | `items[]` — check `name`, `qty`, `unit_price` |
| VAT/tax rates | Tax lines or per-item rates | `items[].taxes` |
| Discount | Per-item or global discount | `items[].discount_percent` |
| Subtotal | Pre-tax total | `subtotal` |
| Total | Final amount on PDF | `total` |

**Currency note:** All stored amounts are in EUR. If the invoice currency is not EUR, the `currency` field shows the original currency and `currencyChange` holds the exchange rate. Multiply stored EUR amounts by `currencyChange` to recover the original face values for comparison.

**Arithmetic:** Use the `calculate` tool for ALL comparisons — never verify totals mentally.

### Step 3: Verify Contact Data

From the document's `contact_id`, call `get_contact(contact_id="<contact_id>")`.

Compare the PDF's seller/supplier information against the stored contact:

| Field | PDF Source | Contact Field |
|-------|-----------|---------------|
| Company name | Seller header | `name` |
| Tax ID (NIF/CIF/VAT) | Seller's tax ID | `nif` |
| Street address | Seller address block | `billAddress.address` |
| City | Seller address | `billAddress.city` |
| Postal code | Seller address | `billAddress.postalCode` |
| Province | Seller address | `billAddress.province` |
| Country | Seller address | `billAddress.country` |
| Tax operation | Intra-EU / reverse charge indicators | `taxOperation` |

**Tax operation check:**
- If the PDF shows intra-EU reverse charge indicators ("Inversión sujeto pasivo", "Reverse charge", "Art. 196 Directive 2006/112/EC"), `taxOperation` should be `"intra"`.
- If the supplier is non-EU (import), `taxOperation` should be `"impexp"`.
- Otherwise, `taxOperation` should typically be `"general"`.

### Step 4: Compile Results

If **no discrepancies** — note the document as verified and proceed to compress.

If **discrepancies found** — follow the path for the current mode:

#### Interactive mode

Pause and present this report to the user:

```
## Review: [Invoice Number] — [Supplier Name]

**Document ID:** [doc_id]
**Status:** ⚠️ Discrepancies found

### Invoice Data
| Field | PDF Value | Stored Value | Match |
|-------|-----------|-------------|-------|
| Invoice # | FAC-2026-042 | FAC-2026-042 | ✅ |
| Date | 2026-02-12 | 2026-02-12 | ✅ |
| Item 1 desc | Consulting | Consultig | ❌ |
| Item 1 price | 100.50 | 100.50 | ✅ |
| Total | 121.61 | 121.61 | ✅ |

### Contact Data
| Field | PDF Value | Stored Value | Match |
|-------|-----------|-------------|-------|
| Name | Acme Corp | Acme Corp | ✅ |
| NIF | B12345678 | B12345678 | ✅ |
| Address | Calle Mayor 1 | Calle Mayor 2 | ❌ |
| Tax Op. | general | general | ✅ |

### Proposed Fixes
- **Document:** Update item 1 description from "Consultig" to "Consulting"
- **Contact:** Update address from "Calle Mayor 2" to "Calle Mayor 1"

**Shall I apply these fixes?** (yes/no/skip)
```

**Wait for user confirmation before making any changes.**

#### Non-interactive mode

Do NOT pause or wait for user input. Append a discrepancy entry to the report file (`${REPORT_FILE}`) and continue to compress and the next document. Do NOT apply fixes.

Use the following format — append one block per document with issues:

```
## [Invoice Number] — [Supplier Name]
- **Document ID:** [doc_id]
- **Contact ID:** [contact_id]
- **Status:** [draft | approved]

### Document discrepancies
- [field]: PDF shows "[pdf_value]", stored as "[stored_value]"

### Contact discrepancies
- [field]: PDF shows "[pdf_value]", stored as "[stored_value]"
```

If the file does not exist, create it with a header line: `# Review Report — ${DATE_FROM} to ${DATE_TO}`.

At the end of the loop, report how many documents were reviewed, how many had discrepancies, and the path to the report file.

### Step 5: Apply Fixes (interactive mode only)

#### Fixing Invoice Data

Call `update_document` with the corrected fields:
```
update_document(
  doc_type="invoiceproviders",
  document_id="<doc_id>",
  items=[...corrected items...],
  date="2026-02-12",
  expenses_account="Services"
)
```

**Draft-only limitation:** `update_document` only works on un-approved (draft) documents. If the document is already approved (status ≠ 0), report this to the user:
```
⚠️ Document [doc_id] is approved and cannot be modified via API.
Manual correction needed in Holded UI.
```

#### Fixing Contact Data

Call `update_contact` with only the fields that need correction:
```
update_contact(
  contact_id="<contact_id>",
  address="Calle Mayor 1"
)
```

Contact updates are partial — only the fields you provide are changed. This is safe to apply on any contact regardless of document status.

---

## What to Check, What to Skip

### Always verify:
- Invoice number matches exactly
- Date matches
- Line item descriptions are reasonable (typos, truncation, missing items)
- Unit prices and quantities match the PDF
- Tax rates are correct (especially reverse charge / ISP)
- Total matches (use `calculate` to cross-check)
- Supplier NIF matches the PDF
- Tax operation is consistent with the invoice type

### Acceptable differences (not discrepancies):
- Minor formatting: "Calle Mayor, 1" vs "Calle Mayor 1"
- Abbreviations: "S.L." vs "SL", "S.A.U." vs "SAU"
- Case differences in names
- Country name variants: "España" vs "Espana" vs "ES"
- Empty stored fields when PDF also lacks the data

### Cannot fix via API:
- Wrong supplier/contact assigned (must delete and recreate document)
- Approved documents (status ≠ 0) — report for manual fix

---

## Completion Checklist

After each iteration, confirm:
- [ ] `review_document` was called for the current document
- [ ] PDF images were examined (all pages)
- [ ] Stored invoice data was compared field by field
- [ ] `get_contact` was called to verify contact data
- [ ] Any arithmetic used `calculate`
- [ ] **Interactive:** Discrepancies were reported to user; fixes applied only after confirmation
- [ ] **Non-interactive:** Discrepancies were appended to `${REPORT_FILE}`; no fixes applied
- [ ] `compress` was called with summary of results
