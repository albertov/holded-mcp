# /events/{eventId}

Update a specific event.

Only the params included in the operation will update the event.

# OpenAPI definition

```json
{
  "openapi": "3.0.0",
  "info": {
    "title": "CRM API",
    "version": "1.0",
    "description": "The Holded’s CRM API is organized around REST, using HTTP responses code to keep you informed about what’s going on. Our endpoints will returns you metada in JSON format directly from Holded."
  },
  "x-samples-languages": [
    "curl",
    "node",
    "ruby",
    "python"
  ],
  "paths": {
    "/events/{eventId}": {
      "parameters": [
        {
          "name": "eventId",
          "in": "path",
          "required": true,
          "schema": {
            "type": "string"
          }
        }
      ],
      "put": {
        "operationId": "Update Event",
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "type": "object",
                "properties": {
                  "name": {
                    "type": "string"
                  },
                  "contactId": {
                    "type": "string"
                  },
                  "contactName": {
                    "type": "string"
                  },
                  "kind": {
                    "type": "string"
                  },
                  "desc": {
                    "type": "string"
                  },
                  "startDate": {
                    "type": "integer"
                  },
                  "duration": {
                    "type": "integer"
                  },
                  "status": {
                    "type": "integer"
                  },
                  "tags": {
                    "type": "array",
                    "items": {
                      "type": "string"
                    }
                  },
                  "locationDesc": {
                    "type": "string"
                  },
                  "leadId": {
                    "type": "string"
                  },
                  "funnelId": {
                    "type": "string"
                  },
                  "userId": {
                    "type": "string"
                  }
                }
              }
            }
          },
          "x-examples": {
            "application/json": {
              "name": "Coffe with Patrick",
              "contactId": "5ab11f1a3697ac00cd0a6423",
              "contactName": "Patrick",
              "kind": "coffee",
              "desc": "meeting to talk about the incoming events",
              "startDate": 1522228026,
              "duration": 3600,
              "status": 0,
              "tags": [
                "tig",
                "tag"
              ],
              "locationDesc": "c/ Llacuna, 12",
              "leadId": "5acb873c12d56e001d137e62",
              "funnelId": "5acb866012d56e00100540e7"
            }
          }
        },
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
                    },
                    "id": {
                      "type": "string"
                    }
                  }
                },
                "examples": {
                  "response": {
                    "value": {
                      "status": 1,
                      "info": "Updated",
                      "id": "5ac4f2cec839ea004e18a463"
                    }
                  }
                }
              }
            }
          }
        },
        "tags": [
          "EVENTS"
        ],
        "description": "Update a specific event.\n\nOnly the params included in the operation will update the event."
      }
    }
  },
  "tags": [
    {
      "name": "EVENTS"
    }
  ],
  "security": [
    {
      "Auth": []
    }
  ],
  "servers": [
    {
      "url": "https://api.holded.com/api/crm/v1"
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