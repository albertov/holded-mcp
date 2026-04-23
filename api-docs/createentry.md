# Create entry

Create a new accounting entry

Use this endpoint to create new accounting entries.

* Provide at least 2 entry lines in your request
* Entry line account must be exact match with an existing accounting account in your Holded account
* Make sure that debit and credit values match
* Entry lines cannot have both debit and credit values
* Debit / Credit can be left empty if value is 0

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
      "name": "Daily Ledger",
      "description": "CRUD Daily Ledger"
    }
  ],
  "paths": {
    "/entry": {
      "post": {
        "tags": [
          "Daily Ledger"
        ],
        "summary": "Create entry",
        "operationId": "createEntry",
        "description": "Create a new accounting entry\n",
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "type": "object",
                "properties": {
                  "date": {
                    "type": "integer",
                    "description": "Timestamp for entry date"
                  },
                  "lines": {
                    "type": "array",
                    "items": {
                      "type": "object",
                      "properties": {
                        "account": {
                          "type": "integer",
                          "description": "Account number for this entry line"
                        },
                        "credit": {
                          "type": "number"
                        },
                        "debit": {
                          "type": "number"
                        },
                        "description": {
                          "type": "string"
                        },
                        "tags": {
                          "type": "array",
                          "items": {
                            "type": "string"
                          }
                        }
                      },
                      "required": [
                        "account"
                      ]
                    }
                  },
                  "notes": {
                    "type": "string",
                    "description": "Entry Note"
                  }
                },
                "required": [
                  "date",
                  "lines"
                ]
              }
            }
          }
        },
        "responses": {
          "200": {
            "description": "The output when an entry has successfully been created",
            "content": {
              "application/json": {
                "schema": {
                  "type": "object",
                  "properties": {
                    "entryGroupId": {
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