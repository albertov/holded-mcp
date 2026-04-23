# /funnels/{funnelId}

Update a specific funnel.

Only the params included in the operation will update the funnel.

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
    "/funnels/{funnelId}": {
      "parameters": [
        {
          "name": "funnelId",
          "in": "path",
          "required": true,
          "schema": {
            "type": "string"
          }
        }
      ],
      "put": {
        "operationId": "Update Funnel",
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "type": "object",
                "properties": {
                  "name": {
                    "type": "string"
                  },
                  "stages": {
                    "type": "array",
                    "items": {
                      "type": "object",
                      "properties": {
                        "stageId": {
                          "type": "string"
                        },
                        "key": {
                          "type": "string"
                        },
                        "name": {
                          "type": "string"
                        },
                        "desc": {
                          "type": "string"
                        }
                      }
                    }
                  },
                  "labels": {
                    "type": "array",
                    "items": {
                      "type": "object",
                      "properties": {
                        "labelId": {
                          "type": "string"
                        },
                        "labelName": {
                          "type": "string"
                        },
                        "labelColor": {
                          "type": "string"
                        }
                      }
                    }
                  },
                  "preferences": {
                    "type": "object",
                    "properties": {
                      "emails": {
                        "type": "array",
                        "items": {
                          "type": "object"
                        }
                      }
                    }
                  },
                  "customFields": {
                    "type": "array",
                    "items": {
                      "type": "object"
                    }
                  }
                }
              }
            }
          },
          "x-examples": {
            "application/json": {
              "name": "Marketing funnel",
              "stages": [
                {
                  "stageId": "5acb866012d56e00100540e2",
                  "key": "leadin",
                  "name": "Lead In",
                  "desc": ""
                },
                {
                  "stageId": "5acb866012d56e00100540e3",
                  "key": "contacted",
                  "name": "Contacted",
                  "desc": ""
                },
                {
                  "stageId": "5acb866012d56e00100540e4",
                  "key": "fitting",
                  "name": "Fitting",
                  "desc": ""
                }
              ],
              "labels": [
                {
                  "labelId": "5acb87b312d56e001b10afa3",
                  "labelName": "Marketing",
                  "labelColor": "#33ffff"
                }
              ],
              "preferences": {
                "emails": []
              },
              "customFields": []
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
          "FUNNELS"
        ],
        "description": "Update a specific funnel.\n\nOnly the params included in the operation will update the funnel."
      }
    }
  },
  "tags": [
    {
      "name": "FUNNELS"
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