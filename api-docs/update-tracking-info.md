# Update tracking info from specific document.

Update tracking info from specific document.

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
    "/documents/{docType}/{documentId}/updatetracking": {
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
                      "data": "Updated"
                    }
                  }
                }
              }
            }
          }
        },
        "operationId": "Update tracking info",
        "summary": "Update tracking info from specific document.",
        "tags": [
          "DOCUMENTS"
        ],
        "description": "Update tracking info from specific document.",
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "type": "object",
                "properties": {
                  "key": {
                    "type": "string",
                    "example": "correos",
                    "description": "key should be one of: {mrw, ups, fedex,tnt, seur, nacex, correos, asm, uspostalservice, dbschenker, royalmail, bluedart, palletways, correosexpress, tourline, other (for custom)}"
                  },
                  "name": {
                    "type": "string",
                    "example": "correos",
                    "description": "name should be one of: {mrw, ups, fedex,tnt, seur, nacex, correos, asm, United States Postal Service, dbschenker, royalmail, bluedart, palletways, correosexpress, tourline, custom name (for custom)}"
                  },
                  "num": {
                    "type": "string",
                    "example": "1,2-3",
                    "description": "Tracking numbers. Can be added more numbers separated by , or -"
                  },
                  "pickUpDate": {
                    "type": "string",
                    "example": "01/01/2020",
                    "description": "pickUpDate should be formated like DD/MM/YYYY"
                  },
                  "deliveryDate": {
                    "type": "string",
                    "example": "01/01/2020",
                    "description": "deliveryDate should be formated like DD/MM/YYYY"
                  },
                  "notes": {
                    "type": "string",
                    "example": "note",
                    "description": "notes for the tracking"
                  }
                }
              }
            }
          }
        }
      },
      "parameters": [
        {
          "name": "documentId",
          "in": "path",
          "required": true,
          "schema": {
            "type": "string"
          }
        },
        {
          "name": "docType",
          "in": "path",
          "required": true,
          "description": "docType should be one of: {salesorder, waybill}",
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