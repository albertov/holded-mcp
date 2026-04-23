# /leads

Create a new lead.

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
      "post": {
        "operationId": "Create Lead",
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "type": "object",
                "properties": {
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
                    "type": "string",
                    "description": "Either Stage ID or exact name are accepted. In the latter case, if there are multiple matches the oldest stage created will be selected."
                  }
                }
              }
            }
          },
          "x-examples": {
            "application/json": {
              "funnelId": "5ab13e373697ac00e305333b",
              "contactId": "5aaa65e05b706400300ad246",
              "contactName": "Gumersindo supply",
              "name": "Gumersindo",
              "value": 48000,
              "potential": 100,
              "dueDate": 1521646788,
              "stageId": "5ab13e373697ac00e3053336"
            }
          }
        },
        "responses": {
          "201": {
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
                      "info": "Created",
                      "id": "5ac4f2cec839ea004e18a463"
                    }
                  }
                }
              }
            }
          }
        },
        "tags": [
          "LEADS"
        ],
        "description": "Create a new lead."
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
    }
  },
  "x-readme": {
    "explorer-enabled": true,
    "proxy-enabled": true
  }
}
```