#!/usr/bin/env bash
# Holded API full shape audit — probes every GET endpoint we use.
# Compares actual API field names/types against our Rust structs.
#
# Usage:  HOLDED_API_KEY=xxx bash scripts/api-shape-audit.sh > api-audit-results.json
#
# Output is pure JSON. No PII — only keys, types, counts, booleans.
# Progress goes to stderr.

set -uo pipefail

if [[ -z "${HOLDED_API_KEY:-}" ]]; then
  echo '{"error": "HOLDED_API_KEY env var is required"}' >&2
  exit 1
fi

BASE="https://api.holded.com/api/invoicing/v1"
AUTH_HEADER="key: $HOLDED_API_KEY"

api() {
  local url="$1"
  local result
  result=$(curl -s -H "$AUTH_HEADER" "$url")
  local rc=$?
  if [[ $rc -ne 0 ]]; then
    echo "  curl failed (rc=$rc) for $url" >&2
    echo "null"
    return
  fi
  # Check if result is valid JSON
  if ! echo "$result" | jq empty 2>/dev/null; then
    echo "  non-JSON response for $url: $(echo "$result" | head -c 200)" >&2
    echo "null"
    return
  fi
  echo "$result"
}

# Helper: extract shape from first element of an array, or handle non-array/empty
shape_of_first() {
  local json="$1"
  local label="$2"
  local jtype
  jtype=$(echo "$json" | jq -r 'type' 2>/dev/null)
  if [[ "$jtype" != "array" ]]; then
    echo "  $label: expected array, got $jtype" >&2
    echo "$json" | jq '{raw_type: type, raw_keys: (if type == "object" then keys else null end)}'
    return
  fi
  local len
  len=$(echo "$json" | jq 'length')
  if [[ "$len" == "0" ]]; then
    echo "  $label: empty array" >&2
    echo '{"keys":[],"field_types":[],"id_analysis":{"has_id":false,"has_underscore_id":false},"count":0}'
    return
  fi
  echo "$json" | jq '{
    keys: ([.[0] | keys[]] | sort),
    field_types: [.[0] | to_entries[] | {key, type: (.value | type)}] | sort_by(.key),
    id_analysis: {
      has_id: (.[0] | has("id")),
      has_underscore_id: (.[0] | has("_id"))
    },
    count: length
  }'
}

# Helper: extract keys/types from a single object
shape_of_object() {
  local json="$1"
  local label="$2"
  local jtype
  jtype=$(echo "$json" | jq -r 'type' 2>/dev/null)
  if [[ "$jtype" != "object" ]]; then
    echo "  $label: expected object, got $jtype" >&2
    echo '{"error": "unexpected type", "raw_type": "'"$jtype"'"}'
    return
  fi
  echo "$json" | jq '{
    keys: ([keys[]] | sort),
    field_types: [to_entries[] | {key, type: (.value | type)}] | sort_by(.key),
    id_analysis: {
      has_id: has("id"),
      has_underscore_id: has("_id")
    }
  }'
}

# Helper: extract shape of products/items sub-array
products_shape() {
  local json="$1"
  # $json is a single document object (or the first element of the list)
  echo "$json" | jq '
    if (.products | type) == "array" and (.products | length) > 0
    then {
      field_name: "products",
      first_item_keys: ([.products[0] | keys[]] | sort),
      first_item_types: [.products[0] | to_entries[] | {key, type: (.value | type)}] | sort_by(.key),
      count: (.products | length)
    }
    elif (.items | type) == "array" and (.items | length) > 0
    then {
      field_name: "items",
      first_item_keys: ([.items[0] | keys[]] | sort),
      first_item_types: [.items[0] | to_entries[] | {key, type: (.value | type)}] | sort_by(.key),
      count: (.items | length)
    }
    else {
      field_name: "neither_found_or_empty",
      has_products: has("products"),
      products_type: (.products | type),
      products_length: (if (.products | type) == "array" then (.products | length) else null end),
      has_items: has("items"),
      items_type: (.items | type),
      items_length: (if (.items | type) == "array" then (.items | length) else null end)
    }
    end
  '
}

RESULTS='{}'

# =========================================================
# 1. Contacts
# =========================================================
echo "1/8  GET /contacts ..." >&2
CONTACTS_RAW=$(api "$BASE/contacts")
CONTACTS_LIST=$(shape_of_first "$CONTACTS_RAW" "contacts list")

CONTACT_ID=$(echo "$CONTACTS_RAW" | jq -r '.[0] | (.id // ._id // empty)' 2>/dev/null || true)
if [[ -n "$CONTACT_ID" ]]; then
  echo "     GET /contacts/$CONTACT_ID ..." >&2
  CONTACT_GET_RAW=$(api "$BASE/contacts/$CONTACT_ID")
  CONTACT_GET=$(shape_of_object "$CONTACT_GET_RAW" "contact get")
else
  echo "     SKIP single contact: no ID" >&2
  CONTACT_GET='"SKIPPED: no contact ID"'
fi

RESULTS=$(echo "$RESULTS" | jq \
  --argjson list "$CONTACTS_LIST" \
  --argjson get "$CONTACT_GET" \
  '. + {"1_contacts": {list: $list, get_single: $get, our_struct_expects: {"id": "_id", "nif": "code", "address": "billAddress"}}}')

# =========================================================
# 2. Documents (purchase)
# =========================================================
echo "2/8  GET /documents/purchase ..." >&2
DOCS_RAW=$(api "$BASE/documents/purchase?page=1")
DOCS_LIST=$(shape_of_first "$DOCS_RAW" "docs list")

# Products shape from first list item
DOCS_PRODUCTS=$(echo "$DOCS_RAW" | jq '.[0]' 2>/dev/null | jq "$(cat <<'JQEOF'
    if (.products | type) == "array" and (.products | length) > 0
    then {
      field_name: "products",
      first_item_keys: ([.products[0] | keys[]] | sort),
      first_item_types: [.products[0] | to_entries[] | {key, type: (.value | type)}] | sort_by(.key),
      count: (.products | length)
    }
    elif (.items | type) == "array" and (.items | length) > 0
    then {
      field_name: "items",
      first_item_keys: ([.items[0] | keys[]] | sort),
      first_item_types: [.items[0] | to_entries[] | {key, type: (.value | type)}] | sort_by(.key),
      count: (.items | length)
    }
    else {
      field_name: "neither_found_or_empty",
      has_products: has("products"),
      products_type: (.products | type),
      products_length: (if (.products | type) == "array" then (.products | length) else null end),
      has_items: has("items"),
      items_type: (.items | type),
      items_length: (if (.items | type) == "array" then (.items | length) else null end)
    }
    end
JQEOF
)" 2>/dev/null || echo '"error extracting products shape"')

DOC_ID=$(echo "$DOCS_RAW" | jq -r '.[0] | (.id // ._id // empty)' 2>/dev/null || true)
if [[ -n "$DOC_ID" ]]; then
  echo "     GET /documents/purchase/$DOC_ID ..." >&2
  DOC_GET_RAW=$(api "$BASE/documents/purchase/$DOC_ID")
  DOC_GET=$(shape_of_object "$DOC_GET_RAW" "doc get")
  DOC_GET_PRODUCTS=$(echo "$DOC_GET_RAW" | jq "$(cat <<'JQEOF'
    if (.products | type) == "array" and (.products | length) > 0
    then {
      field_name: "products",
      first_item_keys: ([.products[0] | keys[]] | sort),
      first_item_types: [.products[0] | to_entries[] | {key, type: (.value | type)}] | sort_by(.key),
      count: (.products | length)
    }
    elif (.items | type) == "array" and (.items | length) > 0
    then {
      field_name: "items",
      first_item_keys: ([.items[0] | keys[]] | sort),
      first_item_types: [.items[0] | to_entries[] | {key, type: (.value | type)}] | sort_by(.key),
      count: (.items | length)
    }
    else {
      field_name: "neither_found_or_empty",
      has_products: has("products"),
      products_type: (.products | type),
      has_items: has("items"),
      items_type: (.items | type)
    }
    end
JQEOF
)" 2>/dev/null || echo '"error extracting get products shape"')
else
  echo "     SKIP single doc: no ID" >&2
  DOC_GET='"SKIPPED: no doc ID"'
  DOC_GET_PRODUCTS='"SKIPPED"'
fi

RESULTS=$(echo "$RESULTS" | jq \
  --argjson list "$DOCS_LIST" \
  --argjson list_products "$DOCS_PRODUCTS" \
  --argjson get "$DOC_GET" \
  --argjson get_products "$DOC_GET_PRODUCTS" \
  '. + {"2_documents": {list: $list, list_products_shape: $list_products, get_single: $get, get_products_shape: $get_products, our_struct_expects: {"id": "_id", "invoice_num": "invoiceNum", "contact": "contactId", "items": "items (not products)"}}}')

# =========================================================
# 3. Taxes
# =========================================================
echo "3/8  GET /taxes ..." >&2
TAXES_RAW=$(api "$BASE/taxes")
TAXES_LIST=$(shape_of_first "$TAXES_RAW" "taxes")

RESULTS=$(echo "$RESULTS" | jq \
  --argjson list "$TAXES_LIST" \
  '. + {"3_taxes": {list: $list, our_struct_expects: {"fields": "key, name, amount, scope, group, type"}}}')

# =========================================================
# 4. Expenses Accounts
# =========================================================
echo "4/8  GET /expensesaccounts ..." >&2
EXPENSES_RAW=$(api "$BASE/expensesaccounts")
EXPENSES_LIST=$(shape_of_first "$EXPENSES_RAW" "expenses")

RESULTS=$(echo "$RESULTS" | jq \
  --argjson list "$EXPENSES_LIST" \
  '. + {"4_expenses_accounts": {list: $list, our_struct_expects: {"fields": "id, name, desc, accountNum"}}}')

# =========================================================
# 5. Numbering Series
# =========================================================
echo "5/8  GET /numberingseries/purchase ..." >&2
SERIES_RAW=$(api "$BASE/numberingseries/purchase")
SERIES_TYPE=$(echo "$SERIES_RAW" | jq -r 'type' 2>/dev/null || echo "unknown")
echo "     response type: $SERIES_TYPE" >&2
if [[ "$SERIES_TYPE" == "array" ]]; then
  SERIES_LIST=$(shape_of_first "$SERIES_RAW" "numbering series")
elif [[ "$SERIES_TYPE" == "object" ]]; then
  # Maybe it returns a single object or a wrapper
  SERIES_LIST=$(echo "$SERIES_RAW" | jq '{
    raw_type: "object_not_array",
    keys: ([keys[]] | sort),
    field_types: [to_entries[] | {key, type: (.value | type)}] | sort_by(.key)
  }')
else
  SERIES_LIST='{"raw_type": "'"$SERIES_TYPE"'", "note": "unexpected response type"}'
fi

RESULTS=$(echo "$RESULTS" | jq \
  --argjson list "$SERIES_LIST" \
  '. + {"5_numbering_series": {list: $list, our_struct_expects: {"id": "_id", "fields": "name, format, lastUsed, type"}}}')

# =========================================================
# 6. Treasuries
# =========================================================
echo "6/8  GET /treasury ..." >&2
TREASURY_RAW=$(api "$BASE/treasury")
TREASURY_LIST=$(shape_of_first "$TREASURY_RAW" "treasury")

RESULTS=$(echo "$RESULTS" | jq \
  --argjson list "$TREASURY_LIST" \
  '. + {"6_treasury": {list: $list, our_struct_expects: {"fields": "id, name, type, balance, accountNumber, iban, swift, bank, bankname"}}}')

# =========================================================
# 7. Date filtering
# =========================================================
echo "7/8  Date filter tests ..." >&2
COUNT_NO_FILTER=$(api "$BASE/documents/purchase" | jq 'length')
COUNT_STARTTMP=$(api "$BASE/documents/purchase?starttmp=1735689600&endtmp=1738368000" | jq 'length')
COUNT_DATEFROM=$(api "$BASE/documents/purchase?dateFrom=1735689600&dateTo=1738368000" | jq 'length')

RESULTS=$(echo "$RESULTS" | jq \
  --argjson nf "$COUNT_NO_FILTER" \
  --argjson st "$COUNT_STARTTMP" \
  --argjson df "$COUNT_DATEFROM" \
  '. + {"7_date_filtering": {total_no_filter: $nf, with_starttmp_endtmp: $st, with_dateFrom_dateTo: $df, starttmp_works: ($st != $nf), dateFrom_works: ($df != $nf)}}')

# =========================================================
# 8. contactid casing
# =========================================================
echo "8/8  contactid casing tests ..." >&2
CID=$(echo "$DOCS_RAW" | jq -r '.[0] | (.contact // .contactId // .contactid // empty)' 2>/dev/null || true)
if [[ -n "$CID" ]]; then
  COUNT_CAMEL=$(api "$BASE/documents/purchase?contactId=$CID" | jq 'length')
  COUNT_LOWER=$(api "$BASE/documents/purchase?contactid=$CID" | jq 'length')
  RESULTS=$(echo "$RESULTS" | jq \
    --argjson nf "$COUNT_NO_FILTER" \
    --argjson cm "$COUNT_CAMEL" \
    --argjson lw "$COUNT_LOWER" \
    '. + {"8_contactid_casing": {total_no_filter: $nf, with_camelCase: $cm, with_lowercase: $lw, camel_filters: ($cm != $nf), lower_filters: ($lw != $nf)}}')
else
  RESULTS=$(echo "$RESULTS" | jq '. + {"8_contactid_casing": "SKIPPED: no contact ref in doc"}')
fi

# =========================================================
# Output
# =========================================================
echo "$RESULTS" | jq .
echo "Done. All endpoints probed." >&2
