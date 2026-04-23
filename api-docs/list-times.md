# /projects/times

List time trackings in projects not archived from 18 months on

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
    "/projects/times": {
      "get": {
        "responses": {
          "200": {
            "description": "",
            "content": {
              "application/json": {
                "schema": {
                  "type": "array",
                  "items": {
                    "type": "object",
                    "properties": {
                      "id": {
                        "type": "string"
                      },
                      "name": {
                        "type": "string"
                      },
                      "timeTracking": {
                        "type": "array",
                        "items": {
                          "type": "object",
                          "properties": {
                            "timeId": {
                              "type": "string"
                            },
                            "duration": {
                              "type": "integer"
                            },
                            "desc": {
                              "type": "string"
                            },
                            "costHour": {
                              "type": "integer"
                            },
                            "userId": {
                              "type": "string"
                            },
                            "taskId": {
                              "type": "string"
                            },
                            "total": {
                              "type": "number"
                            }
                          }
                        }
                      }
                    }
                  }
                },
                "examples": {
                  "response": {
                    "value": [
                      {
                        "id": "5ab390311d6d82002432ec5a",
                        "name": "Building",
                        "timeTracking": [
                          {
                            "timeId": "5ab3d2611d6d82005c4d2082",
                            "duration": 45300,
                            "desc": "timetracking test",
                            "costHour": 35,
                            "userId": "5a05cc5a60cea100094baf22",
                            "taskId": "5ab3cb7d1d6d8200440d4683",
                            "total": 440.41666666667
                          },
                          {
                            "timeId": "5ab4bb421d6d820008184163",
                            "duration": 38760,
                            "desc": "first timetracking",
                            "costHour": 0,
                            "userId": "5a05cc5a60cea100094baf22",
                            "taskId": "5ab3cb7d1d6d8200440d4683",
                            "total": 0
                          }
                        ]
                      }
                    ]
                  }
                }
              }
            }
          }
        },
        "operationId": "List Times",
        "parameters": [
          {
            "name": "start",
            "in": "query",
            "required": false,
            "schema": {
              "type": "integer"
            }
          },
          {
            "name": "end",
            "in": "query",
            "required": false,
            "schema": {
              "type": "integer"
            }
          },
          {
            "name": "archived",
            "in": "query",
            "required": false,
            "schema": {
              "type": "boolean"
            }
          }
        ],
        "tags": [
          "TIME TRACKING"
        ],
        "description": "List time trackings in projects not archived from 18 months on"
      }
    }
  },
  "x-samples-enabled": true,
  "tags": [
    {
      "name": "TIME TRACKING"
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