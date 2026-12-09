#!/bin/sh
#
# A web server for one connection, run by QEMU for the guest: net-test gives
# the guest 10.0.2.100:80 with `guestfwd=...-cmd:` pointing here, so what the
# guest connects to is this script's stdin and stdout. No server, no port, no
# network: the page the guest fetches is made here, from nothing.
#
# It reads the request up to the blank line, answers it, and ends, which
# closes the connection.

request_line=""
while IFS= read -r line; do
    [ -z "$request_line" ] && request_line="$line"
    [ "$line" = "$(printf '\r')" ] && break
done

body="hello from the QEMU guestfwd
you asked: $(printf '%s' "$request_line" | tr -d '\r')
"
printf 'HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\nContent-Length: %s\r\n\r\n%s' "${#body}" "$body"
