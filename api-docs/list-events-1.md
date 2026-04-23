# /events

Get all your events.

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
    "/events": {
      "get": {
        "operationId": "List Events",
        "responses": {
          "200": {
            "description": "",
            "content": {
              "application/json": {
                "schema": {
                  "type": "array",
                  "items": {
                    "$ref": "#/components/schemas/event-output"
                  }
                },
                "examples": {
                  "response": {
                    "value": [
                      {
                        "id": "5ab11f1a3697ac00cd0a6423",
                        "name": "Coffe with P",
                        "contactId": "5ab11f1a3697ac00cd0a6423",
                        "contactName": "Patrick",
                        "kind": "coffee",
                        "desc": "meeting tot alk about the incoming events",
                        "startDate": 1522228026,
                        "endDate": 15222229430,
                        "status": 0,
                        "tags": [
                          "tig",
                          "tag"
                        ],
                        "locationDesc": "c/ Llacuna, 12",
                        "leadId": "5acb873c12d56e001d137e62",
                        "funnelId": "5acb866012d56e00100540e7"
                      },
                      {
                        "id": "5ab13ab03697ac00e3053333",
                        "name": "Dinner with P",
                        "contactId": "",
                        "contactName": null,
                        "kind": "dinner",
                        "desc": null,
                        "startDate": 1521564336,
                        "endDate": 3043132272,
                        "status": 0,
                        "tags": [],
                        "locationDesc": null
                      }
                    ]
                  }
                }
              }
            }
          }
        },
        "tags": [
          "EVENTS"
        ],
        "description": "Get all your events."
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
    },
    "schemas": {
      "event-common": {
        "title": "Event Common",
        "description": "The properties that are shared amongst all versions of the Event model.",
        "type": "object",
        "properties": {
          "id": {
            "type": "string"
          },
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
          "endDate": {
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
          }
        }
      },
      "event-output": {
        "title": "Event Basic Output",
        "description": "The properties that are included when fetching a list of Events.",
        "allOf": [
          {
            "type": "object",
            "properties": {}
          },
          {
            "$ref": "#/components/schemas/event-common"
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