
Strict schema wire format: arbitrary JSON objects inside generic fields must be encoded as {"_entries":[{"key":"original key","value":value}]}, recursively. Arrays/scalars keep their JSON types. This transport encoding is decoded losslessly before application validation. Do not invent extra content.
