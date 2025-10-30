# Makefile for agent-wrapper tools

CC = gcc
CFLAGS = -O2 -Wall -Wextra
INSTALL_DIR = $(HOME)/.local/bin

# Default target
all: landlock-agent

# Build landlock-agent
landlock-agent: landlock-agent.c
	$(CC) $(CFLAGS) -o $@ $<

# Install both tools
install: landlock-agent
	mkdir -p $(INSTALL_DIR)
	cp landlock-agent $(INSTALL_DIR)/
	chmod +x $(INSTALL_DIR)/landlock-agent
	cp bwrap-agent.sh $(INSTALL_DIR)/
	chmod +x $(INSTALL_DIR)/bwrap-agent.sh

# Clean build artifacts
clean:
	rm -f landlock-agent
