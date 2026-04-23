# /bookings/locations/{locationId}/slots

Get a list of available time slots for a location, specifying a service and a date.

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
    "/bookings/locations/{locationId}/slots": {
      "parameters": [
        {
          "name": "locationId",
          "in": "path",
          "required": true,
          "description": "Specific location ID",
          "schema": {
            "type": "string"
          }
        },
        {
          "name": "serviceId",
          "in": "query",
          "required": true,
          "description": "Specific service ID",
          "schema": {
            "type": "string"
          }
        },
        {
          "name": "day",
          "in": "query",
          "required": true,
          "description": "Specific day (yyyy-mm-dd)",
          "schema": {
            "type": "string"
          }
        }
      ],
      "get": {
        "operationId": "Get available slots for location",
        "responses": {
          "200": {
            "description": "",
            "content": {
              "application/json": {
                "schema": {
                  "type": "array",
                  "items": {
                    "$ref": "#/components/schemas/booking-slot"
                  }
                },
                "examples": {
                  "response": {
                    "value": [
                      {
                        "dateTime": 1732615200,
                        "from": "2024-11-26T10:00:00+00:00",
                        "to": "2024-11-26T10:30:00+00:00",
                        "duration": 1800
                      },
                      {
                        "dateTime": 1732616100,
                        "from": "2024-11-26T10:15:00+00:00",
                        "to": "2024-11-26T10:45:00+00:00",
                        "duration": 1800
                      },
                      {
                        "dateTime": 1732617000,
                        "from": "2024-11-26T10:30:00+00:00",
                        "to": "2024-11-26T11:00:00+00:00",
                        "duration": 1800
                      }
                    ]
                  }
                }
              }
            }
          }
        },
        "tags": [
          "BOOKINGS"
        ],
        "description": "Get a list of available time slots for a location, specifying a service and a date."
      }
    }
  },
  "tags": [
    {
      "name": "BOOKINGS"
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
    },
    "schemas": {
      "booking-slot": {
        "title": "Booking Slot Common",
        "description": "Definition of a Slot object.",
        "type": "object",
        "properties": {
          "dateTime": {
            "type": "integer"
          },
          "from": {
            "type": "string"
          },
          "to": {
            "type": "string"
          },
          "duration": {
            "type": "integer"
          }
        }
      }
    }
  },
  "x-readme": {
    "explorer-enabled": true,
    "proxy-enabled": true
  }
}
```