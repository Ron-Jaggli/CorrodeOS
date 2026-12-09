# Verdigris for Linux. `make`, `make test`, `sudo make install`.
#
#   make install                  to /usr/local (set PREFIX to change it)
#   make install PREFIX=$HOME/.local
#   make install DESTDIR=pkg PREFIX=/usr      for a package
#
# ./install.sh is the same thing for a person, with a check of what it needs
# and a word about the PATH afterwards.

PREFIX  ?= /usr/local
DESTDIR ?=
CARGO   ?= cargo
BIN     := target/x86_64-unknown-linux-gnu/release/verdigris

.PHONY: all build test install uninstall clean
all build:
	$(CARGO) build --release --locked

test:
	$(CARGO) test --locked

install: build
	install -Dm755 $(BIN) $(DESTDIR)$(PREFIX)/bin/verdigris
	install -Dm755 packaging/verdigris-open $(DESTDIR)$(PREFIX)/bin/verdigris-open
	install -Dm644 packaging/verdigris.1 $(DESTDIR)$(PREFIX)/share/man/man1/verdigris.1
	install -Dm644 packaging/verdigris.desktop $(DESTDIR)$(PREFIX)/share/applications/verdigris.desktop
	install -Dm644 packaging/verdigris.binfmt $(DESTDIR)$(PREFIX)/share/verdigris/verdigris.binfmt
	sed -i 's|@BINDIR@|$(PREFIX)/bin|' $(DESTDIR)$(PREFIX)/share/verdigris/verdigris.binfmt
ifeq ($(DESTDIR),)
	-update-desktop-database $(PREFIX)/share/applications 2>/dev/null
endif

uninstall:
	rm -f $(DESTDIR)$(PREFIX)/bin/verdigris $(DESTDIR)$(PREFIX)/bin/verdigris-open \
	      $(DESTDIR)$(PREFIX)/share/man/man1/verdigris.1 \
	      $(DESTDIR)$(PREFIX)/share/applications/verdigris.desktop \
	      $(DESTDIR)$(PREFIX)/share/verdigris/verdigris.binfmt
	-rmdir $(DESTDIR)$(PREFIX)/share/verdigris 2>/dev/null

clean:
	$(CARGO) clean
