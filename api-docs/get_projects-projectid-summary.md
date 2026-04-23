# /projects/{projectId}/summary

Get a specific project summary.

# OpenAPI definition

```json
{
  "openapi": "3.0.0",
  "info": {
    "title": "Projects API",
    "version": "1.2",
    "description": "The Holded’s Projects API is organized around REST, using HTTP responses code to keep you informed about what’s going on. Our endpoints will returns you metada in JSON format directly from Holded."
  },
  "x-samples-languages": [
    "curl",
    "node",
    "ruby",
    "python"
  ],
  "paths": {
    "/projects/{projectId}/summary": {
      "get": {
        "responses": {
          "200": {
            "description": "",
            "content": {
              "application/json": {
                "schema": {
                  "type": "object",
                  "properties": {
                    "name": {
                      "type": "string"
                    },
                    "desc": {
                      "type": "string"
                    },
                    "projectEvolution": {
                      "type": "object",
                      "properties": {
                        "tasks": {
                          "type": "object",
                          "properties": {
                            "total": {
                              "type": "integer"
                            },
                            "completed": {
                              "type": "integer"
                            }
                          }
                        },
                        "dueDate": {
                          "type": "integer"
                        }
                      }
                    },
                    "profitability": {
                      "type": "object",
                      "properties": {
                        "sales": {
                          "type": "number"
                        },
                        "expenses": {
                          "type": "object",
                          "properties": {
                            "documents": {
                              "type": "integer"
                            },
                            "personnel": {
                              "type": "number"
                            },
                            "total": {
                              "type": "number"
                            }
                          }
                        },
                        "profit": {
                          "type": "number"
                        }
                      }
                    },
                    "economicStatus": {
                      "type": "object",
                      "properties": {
                        "sales": {
                          "type": "number"
                        },
                        "quoted": {
                          "type": "integer"
                        },
                        "difference": {
                          "type": "number"
                        },
                        "estimatePrice": {
                          "type": "integer"
                        },
                        "billed": {
                          "type": "number"
                        },
                        "collected": {
                          "type": "integer"
                        },
                        "remaining": {
                          "type": "number"
                        }
                      }
                    }
                  }
                },
                "examples": {
                  "response": {
                    "value": {
                      "name": "Building",
                      "desc": "Bulding in Barcelona",
                      "projectEvolution": {
                        "tasks": {
                          "total": 6,
                          "completed": 3
                        },
                        "dueDate": 0
                      },
                      "profitability": {
                        "sales": 1117.18,
                        "expenses": {
                          "documents": 200,
                          "personnel": 15603.333333333,
                          "total": 15803.333333333
                        },
                        "profit": -14686.153333333
                      },
                      "economicStatus": {
                        "sales": 1117.18,
                        "quoted": 34433,
                        "difference": -33315.82,
                        "estimatePrice": 3453456,
                        "billed": 1351.79,
                        "collected": 290,
                        "remaining": 1061.79
                      }
                    }
                  }
                }
              }
            }
          }
        },
        "tags": [
          "PROJECTS"
        ],
        "description": "Get a specific project summary."
      },
      "parameters": [
        {
          "name": "projectId",
          "in": "path",
          "required": true,
          "schema": {
            "type": "string"
          }
        }
      ]
    }
  },
  "x-samples-enabled": true,
  "tags": [
    {
      "name": "PROJECTS"
    }
  ],
  "security": [
    {
      "Auth": []
    }
  ],
  "servers": [
    {
      "url": "https://api.holded.com/api/projects/v1"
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