// This code is part of qrace.
//
// (C) Copyright Chalmers Next Labs AB 2026
//
// This code is licensed under the Apache License, Version 2.0. You may
// obtain a copy of this license in the LICENSE file in the root directory
// of this source tree or at http://www.apache.org/licenses/LICENSE-2.0.
//
// Any modifications or derivative works of this code must retain this
// copyright notice, and modified files need to carry a notice indicating
// that they have been altered from the originals.

package qrace.cloud;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/** The JSON of what a cloud is asked and answers, as Java has none of its own. */
final class Json {
    /** What a number can have in it. */
    private static final String NUMBER_CHARACTERS = "+-.0123456789eE";

    private final String text;
    private int place;

    private Json(String text) {
        this.text = text;
    }

    /** Reads a value, which must be good JSON: a map, a list, a text, a long or a double, a boolean, or null. */
    static Object read(String text) {
        return new Json(text).readValue();
    }

    /** Writes a value that is of the kinds that {@link #read} gives, or any number. */
    static String write(Object value) {
        StringBuilder written = new StringBuilder();
        writeValue(value, written);
        return written.toString();
    }

    /** Reads the value at this place, and goes on to what is after it. */
    private Object readValue() {
        return switch (peek()) {
            case '{' -> readObject();
            case '[' -> readArray();
            case '"' -> readText();
            case 't' -> readWord("true", true);
            case 'f' -> readWord("false", false);
            case 'n' -> readWord("null", null);
            default -> readNumber();
        };
    }

    /** Reads an object, whose names keep their order. */
    private Map<String, Object> readObject() {
        Map<String, Object> object = new LinkedHashMap<>();
        place++;
        while (peek() != '}') {
            String name = readText();
            skip(':');
            object.put(name, readValue());
            skip(',');
        }
        place++;
        return object;
    }

    /** Reads an array. */
    private List<Object> readArray() {
        List<Object> array = new ArrayList<>();
        place++;
        while (peek() != ']') {
            array.add(readValue());
            skip(',');
        }
        place++;
        return array;
    }

    /** Reads a text, and what is escaped in it. */
    private String readText() {
        StringBuilder read = new StringBuilder();
        place++;
        while (text.charAt(place) != '"') {
            char character = text.charAt(place++);
            read.append(character == '\\' ? readEscape() : character);
        }
        place++;
        return read.toString();
    }

    /** Reads what is after a backslash. */
    private char readEscape() {
        char letter = text.charAt(place++);
        return switch (letter) {
            case 'b' -> '\b';
            case 'f' -> '\f';
            case 'n' -> '\n';
            case 'r' -> '\r';
            case 't' -> '\t';
            case 'u' -> {
                place += 4;
                yield (char) Integer.parseInt(text, place - 4, place, 16);
            }
            default -> letter;
        };
    }

    /** Reads a number: a long, unless it has a point or an exponent, or is too large for one. */
    private Number readNumber() {
        int start = place;
        while (place < text.length() && NUMBER_CHARACTERS.indexOf(text.charAt(place)) >= 0) {
            place++;
        }
        String number = text.substring(start, place);
        try {
            return Long.valueOf(number);
        } catch (NumberFormatException error) {
            return Double.valueOf(number);
        }
    }

    /** Goes past a word that stands for a value. */
    private Object readWord(String word, Object value) {
        place += word.length();
        return value;
    }

    /** Gives the next character that is no space. */
    private char peek() {
        while (Character.isWhitespace(text.charAt(place))) {
            place++;
        }
        return text.charAt(place);
    }

    /** Goes past a sign, if it comes next. */
    private void skip(char sign) {
        if (peek() == sign) {
            place++;
        }
    }

    /** Writes a value at the end of what is written. */
    private static void writeValue(Object value, StringBuilder written) {
        switch (value) {
            case null -> written.append("null");
            case String text -> writeText(text, written);
            case Boolean isTrue -> written.append(isTrue);
            case Number number when Double.isFinite(number.doubleValue()) -> written.append(number);
            case Map<?, ?> object -> writeObject(object, written);
            case Iterable<?> array -> writeArray(array, written);
            default -> throw new IllegalArgumentException("JSON has no such value: " + value);
        }
    }

    /** Writes a map as an object. */
    private static void writeObject(Map<?, ?> object, StringBuilder written) {
        written.append('{');
        String separator = "";
        for (Map.Entry<?, ?> entry : object.entrySet()) {
            written.append(separator);
            writeText(String.valueOf(entry.getKey()), written);
            written.append(':');
            writeValue(entry.getValue(), written);
            separator = ",";
        }
        written.append('}');
    }

    /** Writes values as an array. */
    private static void writeArray(Iterable<?> array, StringBuilder written) {
        written.append('[');
        String separator = "";
        for (Object value : array) {
            written.append(separator);
            writeValue(value, written);
            separator = ",";
        }
        written.append(']');
    }

    /** Writes a text, with its quotes. */
    private static void writeText(String text, StringBuilder written) {
        written.append('"');
        for (char character : text.toCharArray()) {
            if (character == '"' || character == '\\') {
                written.append('\\').append(character);
            } else if (character < ' ') {
                written.append(String.format("\\u%04x", (int) character));
            } else {
                written.append(character);
            }
        }
        written.append('"');
    }
}
