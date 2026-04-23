# Create a new employee

Create a new employee in you app.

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
      "name": "Employees",
      "description": "CRUD Employees"
    }
  ],
  "paths": {
    "/employees": {
      "post": {
        "tags": [
          "Employees"
        ],
        "summary": "Create a new employee",
        "operationId": "createEmployee",
        "description": "Create a new employee in you app.",
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "type": "object",
                "properties": {
                  "name": {
                    "type": "string"
                  },
                  "lastName": {
                    "type": "string"
                  },
                  "email": {
                    "type": "string"
                  },
                  "sendInvite": {
                    "type": "boolean"
                  }
                },
                "required": [
                  "name",
                  "lastName",
                  "email"
                ]
              }
            }
          },
          "description": "Employee to add"
        },
        "responses": {
          "201": {
            "description": "employee created",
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