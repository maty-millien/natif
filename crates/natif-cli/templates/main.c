#include <dlfcn.h>
#include <mach-o/dyld.h>
#include <stdio.h>
#include <string.h>

int main(void) {
  char path[4096];
  uint32_t size = sizeof path - 16;
  if (_NSGetExecutablePath(path, &size)) return 1;
  strcpy(strrchr(path, '/'), "/live/0.so");
  void *library = dlopen(path, RTLD_NOW);
  void (*start)(void) = library ? dlsym(library, "natif_main") : NULL;
  if (!start) {
    fprintf(stderr, "%s\n", dlerror());
    return 1;
  }
  start();
}
