# Update a time-tracking

Update a time-tracking.

# OpenAPI definition

```json
{
  "openapi": "3.0.0",
  "info": {
    "description": "The Holded's Team API is organized around REST, using HTTP responses code to keep you informed about what's going on. Our endpoints will returns you metada in JSON format directly from Holded.",
    "version": "1.0.1",
    "title": "Team API",
    "contact": {
      "email": "developers@holded.com"
    }
  },
  "x-samples-languages": [
    "curl",
    "node",
    "ruby",
    "python"
  ],
  "security": [
    {
      "Auth": []
    }
  ],
  "tags": [
    {
      "name": "Employees' time-tracking",
      "description": "CRUD employees' time-tracking"
    }
  ],
  "paths": {
    "/employees/times/{employeeTimeId}": {
      "parameters": [
        {
          "name": "employeeTimeId",
          "in": "path",
          "required": true,
          "schema": {
            "type": "string"
          }
        }
      ],
      "put": {
        "tags": [
          "Employees' time-tracking"
        ],
        "summary": "Update a time-tracking",
        "operationId": "UpdateTime",
        "description": "Update a time-tracking.",
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "type": "object",
                "properties": {
                  "startTmp": {
                    "type": "string"
                  },
                  "endTmp": {
                    "type": "string"
                  }
                },
                "required": [
                  "startTmp",
                  "endTmp"
                ]
              }
            }
          },
          "description": "Employee to update"
        },
        "responses": {
          "200": {
            "description": "time-tracking updated",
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
                }
              }
            }
          }
        }
      }
    }
  },
  "servers": [
    {
      "url": "https://api.holded.com/api/team/v1"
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
  }
}
```