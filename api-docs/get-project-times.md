# /projects/{projectId}/times

Get all your times tracking by project.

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
    "/projects/{projectId}/times": {
      "parameters": [
        {
          "name": "projectId",
          "in": "path",
          "required": true,
          "schema": {
            "type": "string"
          }
        }
      ],
      "get": {
        "operationId": "Get Project Times",
        "responses": {
          "200": {
            "description": "",
            "content": {
              "application/json": {
                "schema": {
                  "type": "array",
                  "items": {
                    "$ref": "#/components/schemas/timeTracking-output"
                  }
                },
                "examples": {
                  "response": {
                    "value": [
                      {
                        "timeId": "5ab3d2611d6d82005c4d2082",
                        "duration": 45300,
                        "desc": "timetracking project",
                        "costHour": 35,
                        "userId": "5a05cc5a60cea100094baf22",
                        "taskId": "5ab3cb7d1d6d8200440d4683",
                        "total": 440.41666666667
                      }
                    ]
                  }
                }
              }
            }
          }
        },
        "tags": [
          "TIME TRACKING"
        ],
        "description": "Get all your times tracking by project."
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
    },
    "schemas": {
      "timeTracking-common": {
        "title": "Timetracking Common",
        "description": "The properties that are shared amongst all versions of the Timetracking model.",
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
      },
      "timeTracking-output": {
        "title": "Timetracking Basic Output",
        "description": "The properties that are included when fetching a list of Timetrackings.",
        "allOf": [
          {
            "type": "object",
            "properties": {}
          },
          {
            "$ref": "#/components/schemas/timeTracking-common"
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