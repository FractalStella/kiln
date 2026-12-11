#pragma once

#include <vector>

// The arguments for Main::setup without Kiln's own `--kiln-shm <file>`; when it is there, *r_shm is the file and the
// windowless display server is registered, so the engine runs as Kiln's host.
std::vector<char *> kiln_host_args(int p_argc, char **p_argv, const char **r_shm);

int kiln_host_loop(const char *p_shm_path);
