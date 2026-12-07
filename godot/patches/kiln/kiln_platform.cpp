#include "kiln_platform.h"

#ifdef _WIN32

#include <fcntl.h>
#include <io.h>
#include <windows.h>

#include <chrono>
#include <condition_variable>
#include <cstring>
#include <mutex>
#include <string>
#include <thread>

void *kiln_map_shared_file(const char *p_path, size_t p_size) {
	HANDLE file = CreateFileA(p_path, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, nullptr, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
	if (file == INVALID_HANDLE_VALUE) {
		return nullptr;
	}
	LARGE_INTEGER size;
	size.QuadPart = (LONGLONG)p_size;
	if (!SetFilePointerEx(file, size, nullptr, FILE_BEGIN) || !SetEndOfFile(file)) {
		CloseHandle(file);
		return nullptr;
	}
	HANDLE mapping = CreateFileMappingA(file, nullptr, PAGE_READWRITE, 0, 0, nullptr);
	if (!mapping) {
		CloseHandle(file);
		return nullptr;
	}
	void *view = MapViewOfFile(mapping, FILE_MAP_ALL_ACCESS, 0, 0, p_size);
	CloseHandle(mapping);
	return view;
}

static std::mutex g_input_mutex;
static std::condition_variable g_input_changed;
static std::string g_input_pending;
static bool g_input_closed = false;

static void read_stdin_forever() {
	HANDLE input = GetStdHandle(STD_INPUT_HANDLE);
	char chunk[65536];
	while (true) {
		DWORD count = 0;
		// Windows reads stdin on a thread: PeekNamedPipe fails on some pipes.
		bool ok = input != INVALID_HANDLE_VALUE && input != nullptr && ReadFile(input, chunk, sizeof(chunk), &count, nullptr);
		std::lock_guard<std::mutex> lock(g_input_mutex);
		if (!ok || count == 0) {
			g_input_closed = true;
			g_input_changed.notify_all();
			return;
		}
		g_input_pending.append(chunk, (size_t)count);
		g_input_changed.notify_all();
	}
}

void kiln_prepare_stdio() {
	_setmode(_fileno(stdout), _O_BINARY);
	std::thread(read_stdin_forever).detach();
}

int kiln_stdin_wait(int p_wait_ms) {
	std::unique_lock<std::mutex> lock(g_input_mutex);
	if (g_input_pending.empty() && !g_input_closed && p_wait_ms > 0) {
		g_input_changed.wait_for(lock, std::chrono::milliseconds(p_wait_ms));
	}
	if (!g_input_pending.empty()) {
		return 1;
	}
	return g_input_closed ? -1 : 0;
}

long kiln_stdin_read(char *p_buffer, size_t p_size) {
	std::lock_guard<std::mutex> lock(g_input_mutex);
	if (g_input_pending.empty()) {
		return g_input_closed ? -1 : 0;
	}
	size_t count = g_input_pending.size() < p_size ? g_input_pending.size() : p_size;
	memcpy(p_buffer, g_input_pending.data(), count);
	g_input_pending.erase(0, count);
	return (long)count;
}

#else

#include <fcntl.h>
#include <poll.h>
#include <sys/mman.h>
#include <unistd.h>

void *kiln_map_shared_file(const char *p_path, size_t p_size) {
	int fd = open(p_path, O_RDWR | O_CREAT | O_TRUNC, 0600);
	if (fd < 0 || ftruncate(fd, (off_t)p_size) != 0) {
		return nullptr;
	}
	void *map = mmap(nullptr, p_size, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
	return map == MAP_FAILED ? nullptr : map;
}

void kiln_prepare_stdio() {
}

int kiln_stdin_wait(int p_wait_ms) {
	struct pollfd pfd = { 0, POLLIN, 0 };
	if (poll(&pfd, 1, p_wait_ms) <= 0) {
		return 0;
	}
	if (!(pfd.revents & POLLIN)) {
		// Hang-up quits the host, so a dead Kiln leaves no engine behind. The shared memory map is never unmapped at exit (the OS does it): the async frame readback still writes into it during shutdown and used to dump core.
		return (pfd.revents & (POLLHUP | POLLERR | POLLNVAL)) ? -1 : 0;
	}
	return 1;
}

long kiln_stdin_read(char *p_buffer, size_t p_size) {
	return (long)read(0, p_buffer, p_size);
}

#endif
