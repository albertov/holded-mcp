# /bookings

Create new booking.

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
    "/bookings": {
      "post": {
        "operationId": "Create Booking",
        "requestBody": {
          "content": {
            "application/json": {
              "schema": {
                "type": "object",
                "properties": {
                  "locationId": {
                    "type": "string"
                  },
                  "serviceId": {
                    "type": "string"
                  },
                  "dateTime": {
                    "type": "integer"
                  },
                  "timezone": {
                    "type": "string"
                  },
                  "language": {
                    "type": "string"
                  },
                  "customFields": {
                    "type": "array",
                    "items": {
                      "type": "object",
                      "properties": {
                        "key": {
                          "type": "string"
                        },
                        "value": {
                          "type": "string"
                        }
                      }
                    }
                  }
                },
                "required": [
                  "locationId",
                  "serviceId",
                  "dateTime",
                  "timezone",
                  "language",
                  "customFields"
                ]
              }
            }
          },
          "x-examples": {
            "application/json": {
              "locationId": "6710e0b21ab397666906c6f4",
              "serviceId": "66704f4a0ace9fc5e30078b5",
              "dateTime": 1730109600,
              "timezone": "Europe/Luxembourg",
              "language": "es",
              "customFields": [
                {
                  "key": "name",
                  "value": "Jon Snow"
                },
                {
                  "key": "email",
                  "value": "jon.snow@somemail.com"
                }
              ]
            }
          }
        },
        "responses": {
          "201": {
            "description": "Booking created successfully",
            "content": {
              "application/json": {
                "schema": {
                  "type": "object",
                  "properties": {
                    "status": {
                      "type": "integer"
                    },
                    "id": {
                      "type": "string"
                    }
                  }
                }
              }
            }
          },
          "410": {
            "description": "Unavailable time slot",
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
                    }
                  }
                }
              }
            }
          }
        },
        "tags": [
          "BOOKINGS"
        ],
        "description": "Create new booking."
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
    }
  },
  "x-readme": {
    "explorer-enabled": true,
    "proxy-enabled": true
  }
}
```