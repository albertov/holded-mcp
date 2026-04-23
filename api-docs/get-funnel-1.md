# /funnels/{funnelId}

Get a specific funnel.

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
      "get": {
        "operationId": "Get Funnel",
        "responses": {
          "200": {
            "description": "",
            "content": {
              "application/json": {
                "schema": {
                  "type": "object",
                  "properties": {
                    "id": {
                      "type": "string"
                    },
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
                    "won": {
                      "type": "object",
                      "properties": {
                        "num": {
                          "type": "integer"
                        },
                        "value": {
                          "type": "integer"
                        }
                      }
                    },
                    "leads": {
                      "type": "object",
                      "properties": {
                        "num": {
                          "type": "integer"
                        },
                        "value": {
                          "type": "integer"
                        }
                      }
                    },
                    "lost": {
                      "type": "object",
                      "properties": {
                        "num": {
                          "type": "integer"
                        },
                        "value": {
                          "type": "integer"
                        }
                      }
                    },
                    "recentWon": {
                      "type": "array",
                      "items": {
                        "type": "string"
                      }
                    },
                    "recentLeads": {
                      "type": "array",
                      "items": {
                        "type": "string"
                      }
                    },
                    "recentLost": {
                      "type": "array",
                      "items": {
                        "type": "string"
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
                },
                "examples": {
                  "response": {
                    "value": {
                      "id": "5acb866012d56e00100540e7",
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
                        },
                        {
                          "stageId": "5acb866012d56e00100540e5",
                          "key": "proposal",
                          "name": "Proposal",
                          "desc": ""
                        },
                        {
                          "stageId": "5acb866012d56e00100540e6",
                          "key": "closing",
                          "name": "Closing",
                          "desc": ""
                        }
                      ],
                      "won": {
                        "num": 2,
                        "value": 3490093
                      },
                      "leads": {
                        "num": 1,
                        "value": 2343546
                      },
                      "lost": {
                        "num": 1,
                        "value": 2334454
                      },
                      "recentWon": [
                        "5acb866f12d56e000a3b0c23",
                        "5acb86b112d56e00110130b2"
                      ],
                      "recentLeads": [
                        "5acb873c12d56e001d137e62"
                      ],
                      "recentLost": [
                        "5acb86e512d56e0016586e32"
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
                }
              }
            }
          }
        },
        "tags": [
          "FUNNELS"
        ],
        "description": "Get a specific funnel."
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