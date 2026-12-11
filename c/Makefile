VM     := nest
CC     := gcc
CFLAGS := -Wall -Wextra -O0 -g
BIN    := acorn
SRC    := main.c

.PHONY: all run clean shell

all: run

run:
	limactl shell $(VM) -- sh -c '$(CC) $(CFLAGS) -o $(BIN) $(SRC) && ./$(BIN)'

clean:
	limactl shell $(VM) -- rm -f $(BIN)

shell:
	limactl shell $(VM)
