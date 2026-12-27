#pragma once

#include <cstddef>
#include <cstdio>

#ifdef _WIN32
#define kiln_lock_stream(stream) _lock_file(stream)
#define kiln_unlock_stream(stream) _unlock_file(stream)
#else
#define kiln_lock_stream(stream) flockfile(stream)
#define kiln_unlock_stream(stream) funlockfile(stream)
#endif

// maps a file of the given size read and write and shared with the other process, null on failure
void *kiln_map_shared_file(const char *p_path, size_t p_size);

// switches stdin and stdout to raw bytes
void kiln_prepare_stdio();

// 1 when stdin has data, 0 when the wait ran out, -1 when stdin is closed
int kiln_stdin_wait(int p_wait_ms);

// bytes read from stdin, zero or less when closed
long kiln_stdin_read(char *p_buffer, size_t p_size);
