# Send Document

Send a specific document by email.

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
    "/documents/{docType}/{documentId}/send": {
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
                    "info": {
                      "type": "string"
                    }
                  }
                },
                "examples": {
                  "response": {
                    "value": {
                      "status": 1,
                      "info": "Document sent"
                    }
                  }
                }
              }
            }
          }
        },
        "operationId": "Send Document",
        "summary": "Send Document",
        "tags": [
          "DOCUMENTS"
        ],
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "type": "object",
                "required": [
                  "emails"
                ],
                "properties": {
                  "mailTemplateId": {
                    "type": "string"
                  },
                  "emails": {
                    "type": "string"
                  },
                  "subject": {
                    "type": "string",
                    "minLength": 10,
                    "description": "Minimum 10 characters"
                  },
                  "message": {
                    "type": "string",
                    "minLength": 20,
                    "description": "Minimum 20 characters"
                  },
                  "docIds": {
                    "type": "string"
                  }
                }
              }
            }
          },
          "x-examples": {
            "application/json": {
              "mailTemplateId": "456lkn5er467522115",
              "emails": "email@example.com, email2@example.com",
              "subject": "subject email",
              "message": "email messages goes here",
              "docIds": ""
            }
          }
        },
        "description": "Send a specific document by email."
      },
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
      ]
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