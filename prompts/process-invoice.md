# Invoice Processing Workflow

Follow this two-phase workflow to process invoices from PDF to Holded:

## Phase 1: Upload and Analyze

Call `begin_invoice_upload` with the PDF file path:
```
begin_invoice_upload(pdf_path="/path/to/invoice.pdf")
```

This returns images of each page. Examine all images carefully to extract:
- Supplier/client name and NIF (tax ID)
- Invoice date and due date
- Line items with descriptions, quantities, unit prices
- VAT and retention percentages per line item
- Total amounts
- Any notes or references

## Phase 2: Create Document

Call `finish_invoice_upload` with the extracted data:
```
finish_invoice_upload({
  "uuid": "<uuid from phase 1>",
  "doc_type": "purchase",
  "contact_name": "Supplier Name",
  "contact_nif": "B12345678",
  "contact_address": "Calle Mayor 1",
  "contact_city": "Madrid",
  "contact_postal_code": "28001",
  "contact_province": "Madrid",
  "contact_country": "Spain",
  "supplier_invoice_num": "FAC-2026-042",
  "date": "2026-02-12",
  "due_date": "2026-03-14",
  "notes": "Optional notes",
  "items": [
    {
      "description": "Service description",
      "units": "1",
      "unit_price": "100.50",
      "vat_percent": "21",
      "retention_percent": "15"
    }
  ],
  "expenses_account": "Services",
  "currency": "eur",
  "total": "121.00"
})
```

## Parameter Reference

- `doc_type`: One of `"purchase"`, `"invoice"`, `"purchaserefund"`, `"creditnote"`, `"receiptnote"`
- `contact_nif`: Required for EU suppliers. Use NIF/CIF/VAT number.
- `supplier_invoice_num`: The supplier's original invoice number (for purchase-side doc types only)
- `date`: ISO 8601 format (YYYY-MM-DD)
- `items[].description`: Line item description
- `items[].units`: Quantity as decimal string (e.g., "1", "1.5")
- `items[].unit_price`: Price per unit as decimal string (e.g., "1234.56")
- `items[].vat_percent`: VAT percentage (e.g., "21")
- `items[].retention_percent`: Retention/IRPF percentage (e.g., "15")
- `items[].discount`: Discount percentage (e.g., "10")
- `total`: Invoice face value total (e.g., "121.00") — pass the total shown on the invoice

## Decimal Format

All numeric string fields use **dot** as decimal separator, no thousands separator.
Examples: `"1234.56"`, `"0.5"`, `"100"`
Never use: `"1.234,56"` or `"1,234.56"`

## Arithmetic Verification

Use the `calculate` tool to verify base amounts only:
```
calculate(expression="100.50 * 3")
```

Do NOT compute VAT, discount, or retention manually — the server handles those with exact decimal math.

## Edge Cases

- **Missing NIF**: Use `list_contacts` to search by name. For non-EU suppliers, proceed with name only.
- **Multi-page invoices**: Examine all pages returned by `begin_invoice_upload`.
- **Ambiguous contacts**: Use `list_contacts` or `find_or_create_supplier` to investigate.
- **Tax percentages**: Use `list_taxes` to verify available tax keys before submission.

## Contact Identification

- The **seller** (issuer) is the supplier for purchase invoices
- The **buyer** is the client for sales invoices
- EU suppliers must have a VAT number (NIF/CIF)
- NIF is the seller's tax ID, found on the invoice header