# Get Document

Get a specific document.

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
    "/documents/{docType}/{documentId}": {
      "parameters": [
        {
          "name": "docType",
          "in": "path",
          "required": true,
          "schema": {
            "type": "string"
          }
        },
        {
          "name": "documentId",
          "in": "path",
          "required": true,
          "schema": {
            "type": "string"
          }
        }
      ],
      "get": {
        "operationId": "getDocument",
        "summary": "Get Document",
        "responses": {
          "200": {
            "description": "",
            "content": {
              "application/json": {
                "schema": {
                  "$ref": "#/components/schemas/document-output-detailed"
                }
              }
            }
          }
        },
        "tags": [
          "DOCUMENTS"
        ],
        "description": "Get a specific document."
      }
    }
  },
  "tags": [
    {
      "name": "DOCUMENTS"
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
      "document-common": {
        "title": "Document Common",
        "description": "The properties that are shared amongst all versions of the Document model.",
        "type": "object",
        "properties": {
          "id": {
            "type": "string"
          },
          "contact": {
            "type": "string"
          },
          "contactName": {
            "type": "string"
          },
          "desc": {
            "type": "string"
          },
          "date": {
            "type": "integer"
          },
          "dueDate": {
            "type": "integer"
          },
          "notes": {
            "type": "string"
          },
          "products": {
            "type": "array",
            "items": {
              "type": "object",
              "properties": {
                "name": {
                  "type": "string"
                },
                "desc": {
                  "type": "string"
                },
                "price": {
                  "type": "integer"
                },
                "units": {
                  "type": "integer"
                },
                "tax": {
                  "type": "integer"
                },
                "discount": {
                  "type": "integer"
                },
                "retention": {
                  "type": "integer"
                },
                "weight": {
                  "type": "integer"
                },
                "costPrice": {
                  "type": "integer"
                },
                "sku": {
                  "type": "string"
                },
                "productId": {
                  "type": "string"
                }
              }
            }
          },
          "tax": {
            "type": "number"
          },
          "subtotal": {
            "type": "number"
          },
          "discount": {
            "type": "integer"
          },
          "total": {
            "type": "number"
          },
          "language": {
            "type": "string"
          },
          "status": {
            "type": "integer"
          },
          "customFields": {
            "type": "array",
            "items": {
              "type": "object",
              "properties": {
                "field": {
                  "type": "string"
                },
                "value": {
                  "type": "string"
                }
              }
            }
          },
          "docNumber": {
            "type": "string"
          },
          "currency": {
            "type": "string"
          },
          "currencyChange": {
            "type": "integer"
          },
          "paymentsTotal": {
            "type": "integer"
          },
          "paymentsPending": {
            "type": "number"
          },
          "paymentsRefunds": {
            "type": "integer"
          },
          "salesChannelId": {
            "type": "string"
          }
        }
      },
      "document-output": {
        "title": "Document Basic Output",
        "description": "The properties that are included when fetching a list of Documents.",
        "allOf": [
          {
            "type": "object",
            "properties": {}
          },
          {
            "$ref": "#/components/schemas/document-common"
          }
        ]
      },
      "document-output-detailed": {
        "title": "Document Detailed Output",
        "description": "The properties that are included when fetching a single Document.",
        "allOf": [
          {
            "$ref": "#/components/schemas/document-output"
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