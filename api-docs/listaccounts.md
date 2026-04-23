# List all your accounting accounts

List all your accounting accounts.

# OpenAPI definition

```json
{
  "openapi": "3.0.0",
  "info": {
    "description": "The Holded's Accounting API is organized around REST, using HTTP responses code to keep you informed about what's going on. Our endpoints will returns you metada in JSON format directly from Holded.",
    "version": "1.0.0",
    "title": "Accounting API",
    "contact": {
      "email": "developers@holded.com"
    }
  },
  "x-samples-languages": [
    "curl",
    "node",
    "ruby",
    "python"
  ],
  "security": [
    {
      "Auth": []
    }
  ],
  "tags": [
    {
      "name": "Chart of Accounts",
      "description": "CRUD Chart of Accounts"
    }
  ],
  "paths": {
    "/chartofaccounts": {
      "get": {
        "tags": [
          "Chart of Accounts"
        ],
        "summary": "List all your accounting accounts",
        "operationId": "listaccounts",
        "description": "List all your accounting accounts.\n",
        "parameters": [
          {
            "name": "starttmp",
            "in": "query",
            "description": "Starting timestamp",
            "schema": {
              "type": "string"
            }
          },
          {
            "name": "endtmp",
            "in": "query",
            "description": "Ending timestamp",
            "schema": {
              "type": "string"
            }
          },
          {
            "name": "includeEmpty",
            "in": "query",
            "description": "Include Empty accounts (0: no include empty, 1: include empty)",
            "required": false,
            "schema": {
              "type": "number",
              "enum": [
                0,
                1
              ]
            }
          }
        ],
        "responses": {
          "200": {
            "description": "search results matching criteria"
          },
          "400": {
            "description": "bad input parameter"
          }
        }
      }
    }
  },
  "servers": [
    {
      "url": "https://api.holded.com/api/accounting/v1"
    }
  ],
  "components": {
    "securitySchemes": {
      "Auth": {
        "type": "apiKey",
        "name": "key",
        "in": "header"
      }
    }
  },
  "x-readme": {
    "explorer-enabled": true,
    "proxy-enabled": true
  }
}
```