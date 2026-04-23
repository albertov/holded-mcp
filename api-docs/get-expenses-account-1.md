# Get Expenses Account

Get a specific expenses account.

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
    "/expensesaccounts/{expensesAccountId}": {
      "parameters": [
        {
          "name": "expensesAccountId",
          "in": "path",
          "required": true,
          "schema": {
            "type": "string"
          }
        }
      ],
      "get": {
        "operationId": "Get Expenses Account",
        "summary": "Get Expenses Account",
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
                      "name": "Exp Account",
                      "desc": "My main expenses accoun",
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
        "description": "Get a specific expenses account."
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