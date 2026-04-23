# Employee clock-out

End counting employee time-tracking.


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
    "/employees/{employeeId}/times/clockout": {
      "parameters": [
        {
          "name": "employeeId",
          "in": "path",
          "required": true,
          "schema": {
            "type": "string"
          }
        }
      ],
      "post": {
        "tags": [
          "Employees' time-tracking"
        ],
        "summary": "Employee clock-out",
        "operationId": "employeeClockout",
        "description": "End counting employee time-tracking.\n",
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "type": "object",
                "properties": {
                  "latitude": {
                    "type": "string",
                    "description": "Eg. -7.45556"
                  },
                  "longitude": {
                    "type": "string",
                    "description": "Eg. 55.55765"
                  }
                }
              }
            }
          },
          "description": "Employee's time to add"
        },
        "responses": {
          "201": {
            "description": "employee's time-tracking ends",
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