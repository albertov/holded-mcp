# List all the time-trackings of all your employees

List all the time-trackings of all your employees.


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
    "/employees/times": {
      "get": {
        "tags": [
          "Employees' time-tracking"
        ],
        "summary": "List all the time-trackings of all your employees",
        "operationId": "listTimes",
        "description": "List all the time-trackings of all your employees.\n",
        "parameters": [
          {
            "in": "query",
            "name": "page",
            "description": "the response is paginated and limited to 500 employees,",
            "required": false,
            "schema": {
              "type": "number"
            }
          }
        ],
        "responses": {
          "200": {
            "description": "search results matching criteria"
          },
          "400": {
            "description": "bad input parameter"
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