Holded MCP server for invoice processing. Use the `process_invoice` prompt for the full workflow. All decimals use dot separator (e.g., 1234.56). Dates are ISO 8601 (YYYY-MM-DD).

## Payment Workflow

To mark a document as paid:

1. Call `list_treasuries` to get available treasury IDs.
2. Present the list to the user and ask them to select which treasury to use.
3. Call `pay_document` with the selected treasury ID.

**Never guess or hardcode treasury IDs.** Invalid treasury IDs cause silent failures.