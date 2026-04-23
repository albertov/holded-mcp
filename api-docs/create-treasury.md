# Create Treasury Account

Note:

The `accountNumber` field expects the number of an accounting account that has already been created. In the case that this field is left blank, a new accounting account with the prefix 572 will be created at the next available account number, using the same name that is provided in the `name` field.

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
    "/treasury": {
      "post": {
        "operationId": "Create Treasury",
        "summary": "Create Treasury Account",
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "$ref": "#/components/schemas/bank-input"
              }
            }
          }
        },
        "responses": {
          "201": {
            "description": "dddd",
            "content": {
              "application/json": {
                "schema": {
                  "$ref": "#/components/schemas/bank-output-detailed"
                },
                "examples": {
                  "response": {
                    "value": {
                      "under": "development"
                    }
                  }
                }
              }
            }
          }
        },
        "tags": [
          "TREASURIES"
        ]
      }
    }
  },
  "tags": [
    {
      "name": "TREASURIES"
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
    },
    "schemas": {
      "bank-common": {
        "title": "Bank Common",
        "description": "The properties that are shared amongst all versions of the Bank model.",
        "type": "object",
        "properties": {
          "id": {
            "type": "string"
          },
          "name": {
            "type": "string"
          },
          "type": {
            "type": "string"
          },
          "balance": {
            "type": "integer"
          },
          "accountNumber": {
            "type": "integer"
          },
          "iban": {
            "type": "string"
          },
          "swift": {
            "type": "string"
          },
          "bank": {
            "type": "string"
          },
          "bankname": {
            "type": "string"
          }
        }
      },
      "bank-input": {
        "title": "Bank Input",
        "description": "The properties that are allowed when creating or updating a Bank.",
        "allOf": [
          {
            "$ref": "#/components/schemas/bank-common"
          },
          {
            "type": "object",
            "properties": {}
          }
        ]
      },
      "bank-output": {
        "title": "Bank Basic Output",
        "description": "The properties that are included when fetching a list of Banks.",
        "allOf": [
          {
            "type": "object",
            "properties": {}
          },
          {
            "$ref": "#/components/schemas/bank-common"
          }
        ]
      },
      "bank-output-detailed": {
        "title": "Bank Detailed Output",
        "description": "The properties that are included when fetching a single Bank.",
        "allOf": [
          {
            "$ref": "#/components/schemas/bank-output"
          },
          {
            "type": "object",
            "properties": {}
          }
        ]
      }
    }
  },
  "x-readme": {
    "explorer-enabled": true,
    "proxy-enabled": true
  }
}
```