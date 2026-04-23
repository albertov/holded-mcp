# /leads

Get all your leads.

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
    "/leads": {
      "get": {
        "operationId": "List Leads",
        "responses": {
          "200": {
            "description": "",
            "content": {
              "application/json": {
                "schema": {
                  "type": "array",
                  "items": {
                    "$ref": "#/components/schemas/lead-output"
                  }
                },
                "examples": {
                  "response": {
                    "value": [
                      {
                        "id": "5ab27cc411aff3003e655fb3",
                        "userId": "5ab13e373697ac00e305444d",
                        "funnelId": "5ab13e373697ac00e305333b",
                        "contactId": "5aaa65e05b706400300ad246",
                        "contactName": "Gumersindo supply",
                        "name": "Gumersindo",
                        "person": 0,
                        "personName": "",
                        "value": 48000,
                        "potential": 100,
                        "dueDate": 1521646788,
                        "stageId": "5ab13e373697ac00e3053336",
                        "createdAt": 1521646788,
                        "updatedAt": 1521659747,
                        "customfields": [
                          {
                            "field": "New",
                            "value": "custom field"
                          },
                          {
                            "field": "other",
                            "value": "custom field"
                          }
                        ],
                        "status": 0,
                        "events": [
                          {
                            "eventId": "5ab2863c11aff300532c40b3",
                            "type": "note",
                            "title": "Lunch!",
                            "desc": "My note",
                            "createdAt": 1521649212,
                            "userId": "5a05cc5a60cea100094baf22"
                          },
                          {
                            "eventId": "5ab294d811aff300587d96c4",
                            "type": "note",
                            "title": "Dinner",
                            "desc": "other event",
                            "createdAt": 1521652952,
                            "userId": ""
                          },
                          {
                            "eventId": "5ab29ba711aff300587d96c5",
                            "type": "note",
                            "title": "Skype",
                            "desc": "with Sindo",
                            "createdAt": 1521654695,
                            "userId": ""
                          }
                        ],
                        "tasks": [
                          {
                            "taskId": "5acb8f0112d56e00201fed93",
                            "taskName": "call",
                            "taskStatus": 1
                          },
                          {
                            "taskId": "5acb8f1212d56e00227196e3",
                            "taskName": "invite to him a coffee",
                            "taskStatus": 0
                          }
                        ],
                        "files": [
                          "config.ini"
                        ]
                      }
                    ]
                  }
                }
              }
            }
          }
        },
        "tags": [
          "LEADS"
        ],
        "description": "Get all your leads."
      }
    }
  },
  "tags": [
    {
      "name": "LEADS"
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
      "lead-common": {
        "title": "Lead Common",
        "description": "The properties that are shared amongst all versions of the Lead model.",
        "type": "object",
        "properties": {
          "id": {
            "type": "string"
          },
          "userId": {
            "type": "string"
          },
          "funnelId": {
            "type": "string"
          },
          "contactId": {
            "type": "string"
          },
          "contactName": {
            "type": "string"
          },
          "name": {
            "type": "string"
          },
          "person": {
            "type": "integer"
          },
          "personName": {
            "type": "string"
          },
          "value": {
            "type": "integer"
          },
          "potential": {
            "type": "integer"
          },
          "dueDate": {
            "type": "integer"
          },
          "stageId": {
            "type": "string"
          },
          "createdAt": {
            "type": "integer"
          },
          "updatedAt": {
            "type": "integer"
          },
          "customFields": {
            "type": "array",
            "items": {
              "type": "object"
            }
          },
          "status": {
            "type": "integer"
          },
          "events": {
            "type": "array",
            "items": {
              "type": "object",
              "properties": {
                "eventId": {
                  "type": "string"
                },
                "type": {
                  "type": "string"
                },
                "title": {
                  "type": "string"
                },
                "desc": {
                  "type": "string"
                },
                "createdAt": {
                  "type": "integer"
                },
                "userId": {
                  "type": "string"
                }
              }
            }
          },
          "tasks": {
            "type": "array",
            "items": {
              "type": "object",
              "properties": {
                "taskId": {
                  "type": "string"
                },
                "taskName": {
                  "type": "string"
                },
                "taskStatus": {
                  "type": "integer"
                }
              }
            }
          },
          "files": {
            "type": "array",
            "items": {
              "type": "string"
            }
          }
        }
      },
      "lead-output": {
        "title": "Lead Basic Output",
        "description": "The properties that are included when fetching a list of Leads.",
        "allOf": [
          {
            "type": "object",
            "properties": {}
          },
          {
            "$ref": "#/components/schemas/lead-common"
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