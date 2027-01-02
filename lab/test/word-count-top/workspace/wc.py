import sys


def main(argv):
    text = open(argv[-1], encoding="utf8").read()
    print(len(text.split()))


if __name__ == "__main__":
    main(sys.argv[1:])
