# Invoice Loop

Process one invoice per iteration from a directory: import into Holded, hide the processed file, then compress context.

## Loop Mechanics

1. **List the directory**
   - Run `ls "${INVOICE_DIR}"`.
   - Capture the first entry exactly as returned.
   - Process one file per iteration.

2. **Import the first invoice** — follow the full workflow below.

3. **Hide processed file**
   - Rename in place: `FILENAME.pdf` -> `.FILENAME.pdf`.
   - Keep the same directory and extension.
   - Use `mv "${INVOICE_DIR}/${FILENAME}" "${INVOICE_DIR}/.${FILENAME}"`.

4. **Compress context**
   - Call `compress` after the iteration is complete.
   - Include: listed directory, selected first file, extracted key invoice fields, chosen expense account, Holded result (`doc_id` if available), and hidden filename.

---

## Invoice Processing Workflow

Follow this two-phase workflow to process each purchase invoice from PDF into Holded.

### Phase 1: Upload and Analyze

Call `begin_invoice_upload` with the PDF file path:
```
begin_invoice_upload(pdf_path="${INVOICE_DIR}/${FILENAME}")
```

This returns a UUID and images of each page. **Examine ALL page images carefully** — important data (NIF, addresses, payment terms) often appears in footers or secondary pages.

#### What to Extract

From the invoice images, identify and extract:

1. **Supplier (SELLER) information** — the company that ISSUED the invoice:
   - Company name -> `contactName`
   - Tax ID (NIF/CIF/VAT number) -> `contactNif`
   - Street address -> `contactAddress`
   - City -> `contactCity`
   - Postal code -> `contactPostalCode`
   - Province/State -> `contactProvince`
   - Country -> `contactCountry`

2. **Invoice metadata:**
   - Invoice number as printed -> `supplierInvoiceNum` (MANDATORY)
   - Invoice date -> `date`
   - Due date -> `dueDate`

3. **Line items** — one entry per product/service line:
   - Description -> `description`
   - Quantity -> `units`
   - Unit price (before taxes) -> `unitPrice`
   - VAT/IVA percentage -> `vatPercent`
   - Retention/IRPF percentage -> `retentionPercent`
   - Discount percentage -> `discount`

4. **Invoice total** as printed -> `total`

#### Extraction Rules

- **NEVER hallucinate.** Only extract values explicitly visible in the document. If a field is missing, ambiguous, or unreadable, omit it. Making up data creates accounting errors.
- **Every invoice MUST have an invoice number.** The `supplierInvoiceNum` field is mandatory. Every real invoice has a number — look for labels like "No factura", "Invoice #", "No", "Ref", etc. If you truly cannot find one after examining all pages, STOP and ask the user.
- **Contact fields = SELLER, not buyer.** The `contact*` fields refer to the SELLER/SUPPLIER/PROVEEDOR — the entity that issued the invoice. The buyer (us) should be ignored.
- **NIF is the SELLER's tax ID.** Invoices show two tax IDs. The seller is the entity at the TOP or labelled "emisor"/"proveedor"/"from". The buyer is "cliente"/"destinatario"/"to"/"bill to". Pick the seller's.
- **EU sellers MUST have a VAT number.** Check header, footer, sidebar, and fine print.
- **Non-EU sellers need a dummy NIF.** Generate one in the format `B000000XX` (the first 5 digits after `B` must be `0`, XX is sequential). Use `list_contacts` to check existing dummy NIFs and pick the next number (e.g., if `B00000003` exists, use `B00000004`).
- **Taxes are fields, NOT line items.** If the invoice lists "I.V.A. 21%" as a separate line, do NOT create a line item for it. Put `21` in `vatPercent` on the corresponding product item. Same for retention — put it in `retentionPercent`.
- **Reverse charge (ISP) requires TWO actions.** Some EU invoices don't charge VAT due to reverse charge / inversion sujeto pasivo (common on intra-EU services). You must do BOTH:
  1. Pass `vatPercent: "p_iva_invsuj"` on every line item — this is a composite tax key that self-assesses VAT on both sides. Do NOT pass `"0"` or omit the field.
  2. Set the supplier's `taxOperation` to `"intra"` when calling `find_or_create_supplier`.
  Signs of reverse charge: "Inversion sujeto pasivo", "Reverse charge", "Art. 196 Directive 2006/112/EC", "Exento de IVA", or an EU invoice with no VAT charged.
  Note: `vatPercent` accepts either a percentage (e.g., `"21"`) or a direct tax key (e.g., `"p_iva_invsuj"`). Use `list_taxes` to discover available keys.
- **Convert comma decimals to dots.** Write `1234.56` not `1234,56`.

#### Special-Case NIFs

These vendors omit their NIF from invoices. Use the value from this table:

| Vendor    | NIF        |
|-----------|------------|
| Anthropic | 86-1696045 |

### Classify and Match

Before creating the document, look up existing data to classify the invoice correctly:

#### Match the Supplier

Call `find_or_create_supplier` with the extracted supplier name and NIF. This searches existing contacts first (by NIF, then by name) and only creates a new one if no match is found. This avoids duplicate suppliers and ensures consistent contact data across invoices.

If the supplier already exists, you can rely on its stored address and tax operation — you only need to pass updated address fields if the invoice shows different information.

#### Choose the Expense Account

Call `list_expenses_accounts` to see the available expense categories. Pick the one that best matches the nature of the invoice (e.g., "Servicios profesionales" for consulting, "Material de oficina" for office supplies, "Software y suscripciones" for SaaS). Pass the chosen name (not account id) as `expensesAccount` when creating the document.

Do NOT guess or invent account names — always consult the list and pick from what exists. If no existing account fits, ask the user whether to create one via `create_expenses_account` or use a catch-all.

### Phase 2: Create Document

Call `finish_invoice_upload` with the extracted data:
```
finish_invoice_upload({
  "uuid": "<uuid from phase 1>",
  "docType": "purchase",
  "contactName": "Supplier Name",
  "contactNif": "B12345678",
  "contactAddress": "Calle Mayor 1",
  "contactCity": "Madrid",
  "contactPostalCode": "28001",
  "contactProvince": "Madrid",
  "contactCountry": "Espana",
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

**Note:** Country names must use exact accented forms (e.g. `Espana` not `Espana`).

Use `docType` `"purchase"` unless the document is clearly a supplier refund (`"purchaserefund"`).

## Parameter Reference

- `docType`: `"purchase"` (supplier invoice) or `"purchaserefund"` (supplier credit/refund). Sales-side types are not supported.
- `contactNif`: Required for EU suppliers. Use NIF/CIF/VAT number from the invoice.
- `supplierInvoiceNum`: The supplier's original invoice number as printed on the invoice.
- `date` / `dueDate`: ISO 8601 format (`YYYY-MM-DD`).
- `items[].description`: Line item description as shown on invoice.
- `items[].units`: Quantity as decimal string (e.g., `"1"`, `"1.5"`).
- `items[].unitPrice`: Price per unit as decimal string (e.g., `"1234.56"`). Pre-tax, pre-discount.
- `items[].vatPercent`: VAT/IVA percentage (e.g., `"21"`) or a direct tax key (e.g., `"p_iva_invsuj"` for reverse charge). The server resolves percentages to the correct tax key automatically.
- `items[].retentionPercent`: Retention/IRPF percentage (e.g., `"15"`). The server resolves this to the correct tax key.
- `items[].discount`: Discount percentage (e.g., `"10"`).
- `expensesAccount`: Name or number of the expense account (e.g., `"Services"` or `"629"`).
- `currency`: Lowercase code — `"eur"`, `"usd"`, etc.
- `total`: Invoice face value total as printed (e.g., `"121.61"`). Pass what the invoice shows rather than computing it — avoids rounding discrepancies.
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
- **Verifying totals**: check that `unitPrice` x `units` matches the line subtotal shown on the invoice
- **Deriving missing values**: if the invoice shows a total and quantity but not the unit price, compute it: `calculate(expression="total / quantity")`
- **Cross-checking**: if the invoice shows both line subtotals and a grand total, verify they add up
- **Currency conversions**: any exchange rate multiplication

Do NOT compute VAT, discount, or retention amounts manually — the server applies those with exact decimal math when creating the document. But DO verify the base amounts (prices, quantities, subtotals) using `calculate`.

## Edge Cases

- **Missing NIF**: Check the special-case table above first. Then use `list_contacts` to search by name. For non-EU suppliers, generate a dummy NIF (`B000000XX`) — see extraction rules above.
- **Multi-page invoices**: Examine ALL pages returned by `begin_invoice_upload`. NIFs and addresses often appear on page 2+ or in footers.
- **Ambiguous contacts**: Use `find_or_create_supplier` for automated lookup/creation, or `list_contacts` to investigate manually.
- **Tax percentages**: If unsure which tax keys exist, use `list_taxes` to verify available tax keys before submission. The server will reject unmatched percentages with a clear error.
- **Reverse charge / Inversion sujeto pasivo**: For intra-EU invoices with no VAT charged, you MUST do both: (1) pass `vatPercent: "p_iva_invsuj"` on every line item (this composite tax key handles the self-assessment on both sides), and (2) set the supplier's `taxOperation` to `"intra"` via `find_or_create_supplier`. Valid `taxOperation` values: `general`, `intra`, `impexp`, `nosujeto`, `receq`, `exento`.
- **Multi-currency**: Set `currency` to the invoice currency (e.g., `"usd"`). The server automatically fetches the historical exchange rate for the invoice date and passes it to Holded as `currencyChange`. The rate is included in the creation result.

## Provider-Specific Hints

### Iberdrola (electricity)

- Provider detection: Supplier name usually `IBERDROLA CLIENTES, S.A.U.`, NIF usually `A-95758389`.
- Field mapping: Supplier invoice number from `No FACTURA`, issue date from `FECHA DE EMISION`, total from `TOTAL` or `TOTAL IMPORTE FACTURA`.
- Expense account: Prefer `Suministros` (account 628...) for electricity invoices.
- Line items: Common breakdown: `Energia`, `Cargos normativos`, `Servicios y otros conceptos`, plus VAT. Validate breakdown totals with `calculate`.

## Completion Checklist

After each iteration, confirm:
- [ ] `ls` was run on `INVOICE_DIR`
- [ ] First listed file was imported into Holded
- [ ] `expensesAccount` was explicitly set (queried from `list_expenses_accounts`)
- [ ] File was hidden via dot-prefix rename
- [ ] `compress` was called
- [ ] Any arithmetic used `calculate`
