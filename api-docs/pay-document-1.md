# Pay Document

Pay one specific document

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
    "/documents/{docType}/{documentId}/pay": {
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
      "post": {
        "responses": {
          "200": {
            "description": "",
            "content": {
              "application/json": {
                "schema": {
                  "type": "object",
                  "properties": {
                    "status": {
                      "type": "integer"
                    },
                    "invoiceId": {
                      "type": "string"
                    },
                    "invoiceNum": {
                      "type": "string"
                    },
                    "paymentId": {
                      "type": "string"
                    }
                  }
                },
                "examples": {
                  "response": {
                    "value": {
                      "status": 1,
                      "invoiceId": "13f14gl5i46ñ5b64vp1535",
                      "invoiceNum": "F170007",
                      "paymentId": "3245bkjblhj3v2k6vl4bhbv145b"
                    }
                  }
                }
              }
            }
          }
        },
        "operationId": "Pay Document",
        "summary": "Pay Document",
        "tags": [
          "DOCUMENTS"
        ],
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "type": "object",
                "properties": {
                  "date": {
                    "type": "integer"
                  },
                  "treasury": {
                    "type": "string",
                    "description": "Your treasury holded's id"
                  },
                  "desc": {
                    "type": "string"
                  },
                  "amount": {
                    "type": "number"
                  }
                },
                "required": [
                  "date",
                  "amount"
                ]
              }
            }
          },
          "x-examples": {
            "application/json": {
              "date": 1513245364,
              "treasury": "4156257683",
              "desc": "description",
              "amount": 345
            }
          }
        },
        "description": "Pay one specific document"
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
    }
  },
  "x-readme": {
    "explorer-enabled": true,
    "proxy-enabled": true
  }
}
```