# Create a new accounting account

Create a new accounting account

Use this endpoint to create a new accounting account.

The prefix parameter takes a 4 digits integer which will be matched with the prefix of the corresponding account in Holded.

*Example: 7000 -> 70000000 Ventas de mercaderías*

The API will create an account at the next available number under this prefix

*Example: 7000 -> 70000001*

If no name is provided, the name will fall back to the name of the parent account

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
    "/account": {
      "post": {
        "tags": [
          "Chart of Accounts"
        ],
        "summary": "Create a new accounting account",
        "operationId": "createAccount",
        "description": "Create a new accounting account\n",
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "type": "object",
                "properties": {
                  "prefix": {
                    "type": "integer",
                    "description": "4 digit prefix of the account to be created"
                  },
                  "name": {
                    "type": "string",
                    "description": "Name of the account to be created (falls back to parent account name if empty)"
                  },
                  "color": {
                    "type": "string",
                    "description": "Hex code"
                  }
                },
                "required": [
                  "prefix"
                ]
              }
            }
          }
        },
        "responses": {
          "200": {
            "description": "The output if an account has successfully been created",
            "content": {
              "application/json": {
                "schema": {
                  "type": "object",
                  "properties": {
                    "accountId": {
                      "type": "string"
                    }
                  }
                }
              }
            }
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