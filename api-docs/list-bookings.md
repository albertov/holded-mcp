# /bookings

Get all your bookings.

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
      "get": {
        "operationId": "List Bookings",
        "responses": {
          "200": {
            "description": "",
            "content": {
              "application/json": {
                "schema": {
                  "type": "array",
                  "items": {
                    "$ref": "#/components/schemas/booking-output"
                  }
                },
                "examples": {
                  "response": {
                    "value": [
                      {
                        "id": "5ab11f1a3697ac00cd0a6423",
                        "startTime": 1726124400,
                        "endTime": 1726125900,
                        "duration": 1500,
                        "createdAt": 1725619450,
                        "updatedAt": 1725619450,
                        "status": "confirmed",
                        "service": [
                          {
                            "id": "66704f4a0ace9fc5e30078b5",
                            "name": "Planchado",
                            "description": "Planchado de pelo",
                            "duration": 1500,
                            "subtotal": [
                              {
                                "amount": 2.48,
                                "currency": "EUR"
                              }
                            ],
                            "total": [
                              {
                                "amount": 3,
                                "currency": "EUR"
                              }
                            ]
                          }
                        ],
                        "space": [
                          {
                            "id": "66ac8cab99b9e2b2310bdd66",
                            "name": "Sala 1A"
                          }
                        ],
                        "outcome": [
                          {
                            "documentId": "6717b925f2753f36670594a6",
                            "type": "salesreceipt",
                            "exportedAt": 1729607974
                          }
                        ],
                        "customFields": [
                          {
                            "key": "name",
                            "label": "Nombre",
                            "type": "text",
                            "value": "Jon Snow"
                          },
                          {
                            "key": "email",
                            "label": "E-mail",
                            "type": "email",
                            "value": "jon.snow@somemail.com"
                          }
                        ]
                      },
                      {
                        "id": "5ab11f1a3697ac00cd0a6422",
                        "startTime": 1726124400,
                        "endTime": 1726125900,
                        "duration": 1500,
                        "createdAt": 1725619450,
                        "updatedAt": 1725619450,
                        "status": "confirmed",
                        "service": [
                          {
                            "id": "66704f4a0ace9fc5e30078b6",
                            "name": "Corte",
                            "description": "Corte de pelo",
                            "duration": 1500,
                            "subtotal": [
                              {
                                "amount": 2.48,
                                "currency": "EUR"
                              }
                            ],
                            "total": [
                              {
                                "amount": 3,
                                "currency": "EUR"
                              }
                            ]
                          }
                        ],
                        "space": [
                          {
                            "id": "66ac8cab99b9e2b2310bdd67",
                            "name": "Sala 1B"
                          }
                        ],
                        "outcome": [
                          {
                            "documentId": "6717b925f2753f36670594a7",
                            "type": "salesreceipt",
                            "exportedAt": 1729607974
                          }
                        ],
                        "customFields": [
                          {
                            "key": "name",
                            "label": "Nombre",
                            "type": "text",
                            "value": "Arya Stark"
                          },
                          {
                            "key": "email",
                            "label": "E-mail",
                            "type": "email",
                            "value": "arya.stark@somemail.com"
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
        "tags": [
          "BOOKINGS"
        ],
        "description": "Get all your bookings."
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
      "booking-common": {
        "title": "Booking Common",
        "description": "The properties that are shared amongst all versions of the Booking model.",
        "type": "object",
        "properties": {
          "id": {
            "type": "string"
          },
          "startTime": {
            "type": "integer"
          },
          "endTime": {
            "type": "integer"
          },
          "duration": {
            "type": "integer"
          },
          "createdAt": {
            "type": "integer"
          },
          "updatedAt": {
            "type": "integer"
          },
          "status": {
            "type": "string"
          },
          "service": {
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
              "duration": {
                "type": "integer"
              },
              "subtotal": {
                "type": "object",
                "properties": {
                  "amount": {
                    "type": "number"
                  },
                  "currency": {
                    "type": "string"
                  }
                }
              },
              "total": {
                "type": "object",
                "properties": {
                  "amount": {
                    "type": "number"
                  },
                  "currency": {
                    "type": "string"
                  }
                }
              }
            }
          },
          "space": {
            "type": "object",
            "properties": {
              "id": {
                "type": "string"
              },
              "name": {
                "type": "string"
              }
            }
          },
          "outcome": {
            "type": "object",
            "properties": {
              "documentId": {
                "type": "string"
              },
              "type": {
                "type": "string"
              },
              "exportedAt": {
                "type": "integer"
              }
            }
          },
          "customFieldsValues": {
            "type": "array",
            "items": {
              "type": "object",
              "properties": {
                "key": {
                  "type": "string"
                },
                "label": {
                  "type": "string"
                },
                "type": {
                  "type": "string"
                },
                "value": {
                  "type": "string"
                }
              }
            }
          }
        }
      },
      "booking-output": {
        "title": "Booking Basic Output",
        "description": "The properties that are included when fetching a list of Booking.",
        "allOf": [
          {
            "type": "object",
            "properties": {}
          },
          {
            "$ref": "#/components/schemas/booking-common"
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