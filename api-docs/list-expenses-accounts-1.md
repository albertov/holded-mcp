# List Expenses Accounts

List all your expenses accounts.

# OpenAPI definition

```json
{
  "openapi": "3.0.0",
  "info": {
    "title": "Invoice API",
    "version": "1.4",
    "description": "The Holded's Invoicing API is organized around REST, using HTTP responses code to keep you informed about what's going on. Our endpoints will returns you metada in JSON format directly from Holded."
  },
  "x-samples-languages": [
    "curl",
    "node",
    "ruby",
    "python"
  ],
  "paths": {
    "/expensesaccounts": {
      "get": {
        "operationId": "List Expenses Accounts",
        "summary": "List Expenses Accounts",
        "responses": {
          "200": {
            "description": "",
            "content": {
              "application/json": {
                "schema": {
                  "type": "object",
                  "properties": {
                    "id": {
                      "type": "string"
                    },
                    "name": {
                      "type": "string"
                    },
                    "desc": {
                      "type": "string"
                    },
                    "color": {
                      "type": "string"
                    },
                    "accNum": {
                      "type": "integer"
                    }
                  }
                },
                "examples": {
                  "response": {
                    "value": {
                      "id": "5aaf8c5f3697ac001f676082",
                      "name": "Exp Account main",
                      "desc": "My main expeses account dude",
                      "color": "#2C0934",
                      "accNum": 60000001
                    }
                  }
                }
              }
            }
          }
        },
        "tags": [
          "EXPENSES ACCOUNTS"
        ],
        "description": "List all your expenses accounts."
      }
    }
  },
  "tags": [
    {
      "name": "EXPENSES ACCOUNTS"
    }
  ],
  "security": [
    {
      "Auth": []
    }
  ],
  "servers": [
    {
      "url": "https://api.holded.com/api/invoicing/v1"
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