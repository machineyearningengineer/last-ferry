# 1. Which release is newest?
curl -s https://dock.example/by/KEY.json; echo

# 2. Fetch that release. Its name is its fingerprint
curl -s https://dock.example/f/RELEASE | shasum -a 256

# 3. Fetch a page, or carry on from byte 10,000
curl -s https://dock.example/f/PAGE | shasum -a 256
curl -s -H "Range: bytes=10000-" https://dock.example/f/PAGE | wc -c | tr -d " "
