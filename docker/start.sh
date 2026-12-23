#!/bin/sh
# Prepares the data volume on the first start and after an image update.
set -eu
app=/opt/ghola
if ! cmp -s "$app/version" ready; then
  rm -f ready
  echo 'Preparing the data volume. The first start downloads about 2 GB.'
  cp -r "$app/files/." .
  node --experimental-strip-types bootstrap.ts models
  node --experimental-strip-types assets.ts
  "$app/bin/studio" prepare
  cp "$app/version" ready
fi
exec "$app/bin/studio"
