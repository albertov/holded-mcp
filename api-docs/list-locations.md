# /bookings/locations

Get all your locations.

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
    "/bookings/locations": {
      "get": {
        "operationId": "List Locations",
        "responses": {
          "200": {
            "description": "List of account locations",
            "content": {
              "application/json": {
                "schema": {
                  "type": "array",
                  "items": {
                    "$ref": "#/components/schemas/location-output"
                  }
                },
                "examples": {
                  "response": {
                    "value": [
                      {
                        "id": "5ab11f1a3697ac00cd0a6423",
                        "name": "Tienda en Girona",
                        "description": "Lorem ipsum dolor sit amet.",
                        "active": true,
                        "availableServices": [
                          "67167a61f7ce326e820ab569",
                          "67167a61f7ce326e820ab568"
                        ]
                      },
                      {
                        "id": "5ab11f1a3697ac00cd0a6424",
                        "name": "Tienda en Barcelona",
                        "description": "Lorem ipsum dolor sit amet.",
                        "active": false,
                        "availableServices": []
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
        "description": "Get all your locations."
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
      "location-common": {
        "title": "Location Common",
        "description": "The properties that are shared amongst all versions of the Location model.",
        "type": "object",
        "properties": {
          "id": {
            "type": "string"
          },
          "name": {
            "type": "string"
          },
          "description": {
            "type": "string"
          },
          "active": {
            "type": "boolean"
          },
          "availableServices": {
            "type": "array",
            "items": {
              "type": "string"
            }
          }
        }
      },
      "location-output": {
        "title": "Location Basic Output",
        "description": "The properties that are included when fetching a list of Locations.",
        "allOf": [
          {
            "type": "object",
            "properties": {}
          },
          {
            "$ref": "#/components/schemas/location-common"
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