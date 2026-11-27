#include "kiln_platform.h"

#ifdef _WIN32

#include <fcntl.h>
#include <io.h>
#include <windows.h>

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

void kiln_prepare_stdio() {
	_setmode(_fileno(stdin), _O_BINARY);
	_setmode(_fileno(stdout), _O_BINARY);
}

int kiln_stdin_wait(int p_wait_ms) {
	HANDLE input = GetStdHandle(STD_INPUT_HANDLE);
	if (input == INVALID_HANDLE_VALUE || input == nullptr) {
		return -1;
	}
	if (GetFileType(input) != FILE_TYPE_PIPE) {
		return 1;
	}
	int waited = 0;
	while (true) {
		DWORD available = 0;
		if (!PeekNamedPipe(input, nullptr, 0, nullptr, &available, nullptr)) {
			return -1;
		}
		if (available > 0) {
			return 1;
		}
		if (waited >= p_wait_ms) {
			return 0;
		}
		Sleep(1);
		waited++;
	}
}

long kiln_stdin_read(char *p_buffer, size_t p_size) {
	HANDLE input = GetStdHandle(STD_INPUT_HANDLE);
	DWORD count = 0;
	if (!ReadFile(input, p_buffer, (DWORD)p_size, &count, nullptr)) {
		return -1;
	}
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
		return (pfd.revents & (POLLHUP | POLLERR | POLLNVAL)) ? -1 : 0;
	}
	return 1;
}

long kiln_stdin_read(char *p_buffer, size_t p_size) {
	return (long)read(0, p_buffer, p_size);
}

#endif
