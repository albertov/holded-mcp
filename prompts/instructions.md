Holded MCP server for processing purchase invoices. Use the `process_invoice` prompt for the full workflow.

## Critical Rules

1. **NEVER hallucinate.** Only extract values explicitly visible in the document. If a field is missing, ambiguous, or unreadable → omit it (pass null/skip the field). Making up data creates accounting errors.
2. **Contact = SELLER, not buyer.** `contactName`, `contactNif`, `contactAddress`, `contactCity`, etc. refer to the **SELLER / SUPPLIER / PROVEEDOR** — the company that ISSUED the invoice. They are NOT the customer or buyer. The buyer is us — ignore our own data.
3. **NIF is the SELLER's tax ID, NEVER the buyer's.** Invoices show two tax IDs: the seller's and the buyer's (ours). Pick the one next to the seller/supplier/emisor name. If unsure which is which: the seller is the entity at the TOP of the invoice or the one labelled "emisor"/"proveedor"/"from". The buyer is labelled "cliente"/"destinatario"/"to"/"bill to".
4. **EU sellers MUST have a VAT number.** EU invoices are legally required to show VAT/NIF/CIF/Tax ID. Check header, footer, sidebar, and fine print.
   - **Non-EU sellers**: generate a dummy NIF in the format `B000000XX` where XX is a sequential number. Use `list_contacts` to check existing dummy NIFs and pick the next available number (e.g., if `B00000001` and `B00000002` exist, use `B00000003`). The first 5 digits after `B` must always be `0`.
5. **Taxes go in line item fields, NOT as separate line items.** IVA/VAT goes in `vatPercent` on the same line item. Retention/IRPF goes in `retentionPercent`. NEVER create a separate line item for a tax line. If the invoice lists "I.V.A. 21%" as a line, that is NOT a product — put `21` in `vatPercent` of the corresponding product item.
   - **Reverse charge (ISP) requires TWO actions:** (1) pass `vatPercent: "p_iva_invsuj"` on every line item — this composite key self-assesses VAT on both sides; do NOT pass `"0"` or omit the field, and (2) set the supplier's `taxOperation` to `"intra"` via `find_or_create_supplier`.
6. **Every invoice MUST have an invoice number.** The `supplierInvoiceNum` field is mandatory. Every real invoice has one — search all pages thoroughly.
7. **Always consult existing data before creating.** Use `find_or_create_supplier` to match suppliers (avoids duplicates). Use `list_expenses_accounts` to pick the best expense category for each invoice — never guess account names.
8. **NEVER do arithmetic mentally.** Always use the `calculate` tool for any computation — totals, subtotals, unit prices, verifications, currency conversions. LLMs make silent rounding and arithmetic errors. The `calculate` tool uses exact decimal math.

### Special-Case NIFs

These vendors omit their NIF from invoices. Use the value from this table:

| Vendor    | NIF        |
|-----------|------------|
| Anthropic | 86-1696045 |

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